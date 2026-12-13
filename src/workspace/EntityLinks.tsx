import { CalendarDays, Layers, ListCheck, Plug, Search, Trash2, UserCircle, X } from '../components/icons';
import { useEffect, useRef, useState } from 'react';
import { useNowlyRepository } from '../data/RepositoryContext';
import { t } from '../i18n';
import { requestModal } from '../lib/modal-store';
import type { EntityLink, LinkEntityKind } from './workspace-model';
import './workspace.css';

type Props = {
  entityType: LinkEntityKind;
  entityId: string;
  readOnly?: boolean;
};

function messageOf(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('common.opFailed');
}

function iconFor(kind: LinkEntityKind) {
  switch (kind) {
    case 'task':
      return <ListCheck aria-hidden="true" />;
    case 'project':
      return <Layers aria-hidden="true" />;
    case 'meeting':
      return <CalendarDays aria-hidden="true" />;
    default:
      return <UserCircle aria-hidden="true" />;
  }
}

/** Opens the record behind a link, in whatever surface owns it. */
function openLink(link: EntityLink) {
  switch (link.entityType) {
    case 'task':
      requestModal({ type: 'task-open', taskId: link.entityId, trigger: null });
      break;
    case 'meeting':
      requestModal({ type: 'meeting-edit', meetingId: link.entityId, trigger: null });
      break;
    case 'contact':
      requestModal({ type: 'contact-card', contactId: link.entityId, trigger: null });
      break;
    case 'project':
      // The projects module owns the project card; ask it to open one.
      window.dispatchEvent(new CustomEvent('resa-open-project', { detail: link.entityId }));
      break;
  }
}

/**
 * The two-way links of one record.
 *
 * A link is stored in both directions, so the same panel on the other record
 * lists this one. Titles are resolved at read time, so renaming a task updates
 * every place that links to it.
 */
export function EntityLinks({ entityType, entityId, readOnly = false }: Props) {
  const repository = useNowlyRepository();
  const [links, setLinks] = useState<EntityLink[]>([]);
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState('');
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<EntityLink[]>([]);
  const [searching, setSearching] = useState(false);
  const [busy, setBusy] = useState(false);
  const searchTimer = useRef<number | null>(null);

  const supported = typeof repository.listEntityLinks === 'function'
    && typeof repository.addEntityLink === 'function';

  useEffect(() => {
    if (!supported) {
      setStatus('ready');
      return;
    }
    let cancelled = false;
    setStatus('loading');
    repository
      .listEntityLinks!(entityType, entityId)
      .then((rows) => {
        if (cancelled) return;
        setLinks(rows);
        setStatus('ready');
      })
      .catch((failure) => {
        if (cancelled) return;
        setStatus('error');
        setError(messageOf(failure));
      });
    return () => {
      cancelled = true;
    };
  }, [repository, entityType, entityId, supported]);

  // Search is debounced: typing a name should not fire one query per keystroke.
  useEffect(() => {
    if (searchTimer.current !== null) window.clearTimeout(searchTimer.current);
    const trimmed = query.trim();
    if (!trimmed || !repository.searchEntityLinks) {
      setResults([]);
      setSearching(false);
      return;
    }
    setSearching(true);
    searchTimer.current = window.setTimeout(() => {
      repository
        .searchEntityLinks!(trimmed, entityType, entityId, 12)
        .then((rows) => {
          const linked = new Set(links.map((link) => `${link.entityType}:${link.entityId}`));
          setResults(rows.filter((row) => !linked.has(`${row.entityType}:${row.entityId}`)));
        })
        .catch(() => setResults([]))
        .finally(() => setSearching(false));
    }, 220);
    return () => {
      if (searchTimer.current !== null) window.clearTimeout(searchTimer.current);
    };
  }, [query, repository, entityType, entityId, links]);

  async function add(link: EntityLink) {
    if (!repository.addEntityLink) return;
    setBusy(true);
    setError('');
    try {
      await repository.addEntityLink(entityType, entityId, link.entityType, link.entityId);
      const rows = await repository.listEntityLinks!(entityType, entityId);
      setLinks(rows);
      setQuery('');
      setResults([]);
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setBusy(false);
    }
  }

  async function remove(link: EntityLink) {
    if (!repository.removeEntityLink) return;
    setBusy(true);
    setError('');
    try {
      await repository.removeEntityLink(entityType, entityId, link.entityType, link.entityId);
      setLinks((rows) =>
        rows.filter((row) => !(row.entityType === link.entityType && row.entityId === link.entityId))
      );
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setBusy(false);
    }
  }

  if (!supported) return null;

  return (
    <section className="entity-links" aria-label={t('links.title')}>
      <header className="entity-links__head">
        <h4>
          <Plug aria-hidden="true" />
          {t('links.title')}
        </h4>
        <span className="entity-links__count">{links.length}</span>
      </header>

      {!readOnly ? (
        <div className="entity-links__search">
          <Search aria-hidden="true" />
          <input
            type="search"
            className="good-input"
            value={query}
            placeholder={t('links.searchPlaceholder')}
            aria-label={t('links.searchPlaceholder')}
            onChange={(event) => setQuery(event.target.value)}
          />
          {query ? (
            <button
              type="button"
              className="good-icon-button"
              aria-label={t('links.clearSearch')}
              onClick={() => setQuery('')}
            >
              <X aria-hidden="true" />
            </button>
          ) : null}
        </div>
      ) : null}

      {query.trim() ? (
        <ul className="entity-links__results" role="listbox" aria-label={t('links.results')}>
          {searching ? (
            <li className="entity-links__muted">{t('links.searching')}</li>
          ) : results.length === 0 ? (
            <li className="entity-links__muted">{t('links.noResults')}</li>
          ) : (
            results.map((row) => (
              <li key={`${row.entityType}:${row.entityId}`}>
                <button
                  type="button"
                  className="entity-links__result"
                  disabled={busy}
                  onClick={() => void add(row)}
                >
                  <span className={`entity-links__icon entity-links__icon--${row.entityType}`}>
                    {iconFor(row.entityType)}
                  </span>
                  <span className="entity-links__meta">
                    <span className="entity-links__name">{row.title}</span>
                    <span className="entity-links__sub">
                      {t(`links.types.${row.entityType}`)}
                      {row.subtitle ? ` · ${row.subtitle}` : ''}
                    </span>
                  </span>
                </button>
              </li>
            ))
          )}
        </ul>
      ) : null}

      {error ? <p role="alert" className="entity-links__error">{error}</p> : null}

      {status === 'loading' ? (
        <p className="entity-links__muted">{t('links.loading')}</p>
      ) : links.length === 0 ? (
        <p className="entity-links__muted">{t('links.empty')}</p>
      ) : (
        <ul className="entity-links__list">
          {links.map((link) => (
            <li key={`${link.entityType}:${link.entityId}`} className="entity-links__item">
              <button
                type="button"
                className="entity-links__open"
                title={link.title}
                onClick={() => openLink(link)}
              >
                <span className={`entity-links__icon entity-links__icon--${link.entityType}`}>
                  {iconFor(link.entityType)}
                </span>
                <span className="entity-links__meta">
                  <span className="entity-links__name">{link.title}</span>
                  <span className="entity-links__sub">
                    {t(`links.types.${link.entityType}`)}
                    {link.subtitle ? ` · ${link.subtitle}` : ''}
                  </span>
                </span>
              </button>
              {!readOnly ? (
                <button
                  type="button"
                  className="good-icon-button entity-links__remove"
                  aria-label={t('links.remove')}
                  title={t('links.remove')}
                  disabled={busy}
                  onClick={() => void remove(link)}
                >
                  <Trash2 aria-hidden="true" />
                </button>
              ) : null}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
