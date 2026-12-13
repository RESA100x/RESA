import { FileText, Paperclip, Plus, Trash2 } from '../components/icons';
import { useEffect, useRef, useState } from 'react';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { useNowlyRepository } from '../data/RepositoryContext';
import { t } from '../i18n';
import {
  ATTACHMENT_ACCEPT,
  formatByteSize,
  isAllowedAttachmentName,
  isDisplayableImage,
  MAX_ATTACHMENT_BYTES,
  type Attachment
} from '../lib/attachment';
import type { AttachmentEntityKind } from './workspace-model';
import './workspace.css';

type Props = {
  entityType: AttachmentEntityKind;
  entityId: string;
  readOnly?: boolean;
};

function messageOf(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('common.opFailed');
}

/**
 * Files attached to one task, project or meeting.
 *
 * The bytes live in the shared attachment store, so a file attached here is the
 * same file the rich-text editor embeds and the backup already carries. This
 * panel only records which record owns which file.
 */
export function EntityAttachments({ entityType, entityId, readOnly = false }: Props) {
  const repository = useNowlyRepository();
  const [items, setItems] = useState<Attachment[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [pendingRemove, setPendingRemove] = useState<Attachment | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const urls = useRef<Set<string>>(new Set());

  const supported = typeof repository.listEntityAttachments === 'function'
    && typeof repository.addEntityAttachment === 'function';

  useEffect(() => {
    if (!supported) {
      setStatus('ready');
      return;
    }
    let cancelled = false;
    setStatus('loading');
    repository
      .listEntityAttachments!(entityType, entityId)
      .then(async (rows) => {
        if (cancelled) return;
        setItems(rows);
        setStatus('ready');
        const images = rows.filter((row) => isDisplayableImage(row.mime) && repository.readAttachment);
        const next: Record<string, string> = {};
        await Promise.all(
          images.map(async (row) => {
            try {
              const bytes = await repository.readAttachment!(row.id);
              const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: row.mime }));
              urls.current.add(url);
              next[row.id] = url;
            } catch {
              // A row whose bytes are gone still lists; it just has no preview.
            }
          })
        );
        if (!cancelled) setThumbs(next);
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

  useEffect(
    () => () => {
      for (const url of urls.current) URL.revokeObjectURL(url);
      urls.current.clear();
    },
    []
  );

  async function upload(file: File) {
    if (!repository.addEntityAttachment) return;
    setError('');
    if (!isAllowedAttachmentName(file.name)) {
      setError(t('attachments.unsupported'));
      return;
    }
    if (file.size > MAX_ATTACHMENT_BYTES) {
      setError(t('attachments.tooLarge'));
      return;
    }
    setBusy(true);
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      await repository.addEntityAttachment(entityType, entityId, file.name, bytes);
      const rows = await repository.listEntityAttachments!(entityType, entityId);
      setItems(rows);
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setBusy(false);
      if (inputRef.current) inputRef.current.value = '';
    }
  }

  async function remove(attachment: Attachment) {
    if (!repository.removeEntityAttachment) return;
    setBusy(true);
    setError('');
    try {
      await repository.removeEntityAttachment(entityType, entityId, attachment.id);
      setItems((rows) => rows.filter((row) => row.id !== attachment.id));
      setPendingRemove(null);
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setBusy(false);
    }
  }

  if (!supported) return null;

  return (
    <section className="entity-attachments" aria-label={t('attachments.title')}>
      <header className="entity-attachments__head">
        <h4>
          <Paperclip aria-hidden="true" />
          {t('attachments.title')}
        </h4>
        {!readOnly ? (
          <label className={`good-button good-button--ghost entity-attachments__add${busy ? ' is-busy' : ''}`}>
            <Plus aria-hidden="true" />
            {t('attachments.add')}
            <input
              ref={inputRef}
              type="file"
              accept={ATTACHMENT_ACCEPT}
              disabled={busy}
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) void upload(file);
              }}
            />
          </label>
        ) : null}
      </header>
      {error ? <p role="alert" className="entity-attachments__error">{error}</p> : null}
      {status === 'loading' ? (
        <p className="entity-attachments__muted">{t('attachments.loading')}</p>
      ) : items.length === 0 ? (
        <p className="entity-attachments__muted">{t('attachments.empty')}</p>
      ) : (
        <ul className="entity-attachments__list">
          {items.map((item) => (
            <li key={item.id} className="entity-attachments__item">
              <button
                type="button"
                className="entity-attachments__open"
                title={item.fileName}
                onClick={() => {
                  if (repository.openAttachment) {
                    void repository.openAttachment(item.id).catch((failure) => setError(messageOf(failure)));
                  }
                }}
              >
                <span className="entity-attachments__thumb" aria-hidden="true">
                  {thumbs[item.id]
                    ? <img src={thumbs[item.id]} alt="" />
                    : <FileText />}
                </span>
                <span className="entity-attachments__meta">
                  <span className="entity-attachments__name">{item.fileName}</span>
                  <span className="entity-attachments__size">{formatByteSize(item.byteSize)}</span>
                </span>
              </button>
              {!readOnly ? (
                <button
                  type="button"
                  className="good-icon-button entity-attachments__remove"
                  aria-label={t('attachments.remove')}
                  title={t('attachments.remove')}
                  disabled={busy}
                  onClick={() => setPendingRemove(item)}
                >
                  <Trash2 aria-hidden="true" />
                </button>
              ) : null}
            </li>
          ))}
        </ul>
      )}
      {pendingRemove ? (
        <ConfirmDialog
          title={t('attachments.removeTitle')}
          description={t('attachments.removeDesc', { name: pendingRemove.fileName })}
          tone="danger"
          confirmLabel={t('common.delete')}
          busyLabel={t('common.deleting')}
          busy={busy}
          onCancel={() => setPendingRemove(null)}
          onConfirm={() => void remove(pendingRemove)}
        />
      ) : null}
    </section>
  );
}
