import { AlertTriangle, ChevronLeft, ChevronRight, Wallet } from '../components/icons';
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { t, isRtl } from '../i18n';
import { emptyContactProfile } from '../phonebook/contact-model';
import { useContacts } from '../phonebook/useContacts';
import { FinanceDialog } from './FinanceDialog';
import {
  FINANCE_DIRECTION_COLORS,
  displayFinanceDate,
  dueLabel,
  financeStats,
  formatMoney,
  upcomingDues
} from './finance-model';
import { useFinance } from './useFinance';
import './finance.css';

// A single cell is a live summary card; a wider cell becomes the board with
// the next due dates. The switch follows the cell the user gave the module.
const BOARD_MIN_WIDTH = 320;

function initialsOf(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return '؟';
  if (parts.length === 1) return parts[0].slice(0, 2);
  return `${parts[0][0]}${parts[1][0]}`;
}

export function FinanceWidget({ readOnly = false, mobile = false }: { readOnly?: boolean; mobile?: boolean }) {
  const { entries, reload, createEntry, updateEntry, deleteEntry, addPayment, updatePayment, deletePayment } =
    useFinance();
  const { contacts, createContact } = useContacts();
  const [open, setOpen] = useState(false);
  const [openId, setOpenId] = useState<string | null>(null);
  const [wide, setWide] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const tileRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const element = rootRef.current;
    if (!element || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver((rows) => {
      setWide((rows[0]?.contentRect.width ?? 0) >= BOARD_MIN_WIDTH);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const stats = financeStats(entries.data);
  const upcoming = upcomingDues(entries.data, 3);
  const count = entries.data.length;
  const failed = entries.status === 'error';
  const ready = entries.status === 'ready';
  const detail = failed ? (entries.message ?? t('finance.readError')) : t('finance.count', { count });

  function openDialog(id: string | null) {
    if (readOnly) return;
    setOpenId(id);
    setOpen(true);
  }

  const dialogElement = (
    <FinanceDialog
      key={openId ?? 'ledger'}
      inline={mobile}
      readOnly={readOnly}
      resource={entries}
      contacts={contacts.data}
      initialEntryId={openId}
      restoreFocusRef={tileRef}
      onRetry={reload}
      onClose={() => setOpen(false)}
      onCreate={createEntry}
      onUpdate={updateEntry}
      onDelete={deleteEntry}
      onAddPayment={addPayment}
      onUpdatePayment={updatePayment}
      onDeletePayment={deletePayment}
      onCreateContact={(name) => createContact(emptyContactDraft(name))}
    />
  );
  const dialog = open ? dialogElement : null;

  if (mobile) {
    return <div className="widget-content finance-widget">{dialogElement}</div>;
  }

  const net = stats.net;
  const netClass = net < 0 ? 'is-negative' : 'is-positive';

  return (
    <div className="widget-content finance-widget" ref={rootRef}>
      {wide ? (
        <div className="finance-board">
          <header className="finance-board__head">
            <span className="finance-board__badge" aria-hidden="true">
              <Wallet size={18} />
            </span>
            <div className="finance-board__title">
              <span className="finance-board__label">{t('finance.statNet')}</span>
              <strong className={netClass}>{formatMoney(net, 'IRT')}</strong>
            </div>
            <span className="finance-board__count">{t('finance.count', { count })}</span>
          </header>

          <div className="finance-board__stats">
            <div className="finance-board__stat is-receivable">
              <span>{t('finance.statReceivable')}</span>
              <strong>{formatMoney(stats.receivable, 'IRT')}</strong>
            </div>
            <div className="finance-board__stat is-payable">
              <span>{t('finance.statPayable')}</span>
              <strong>{formatMoney(stats.payable, 'IRT')}</strong>
            </div>
          </div>

          <div className="finance-board__section">
            <div className="finance-board__section-head">
              <span>{t('finance.boardUpcoming')}</span>
              {stats.overdue > 0 ? (
                <em className="finance-board__alert">
                  <AlertTriangle size={12} aria-hidden="true" />
                  {t('finance.overdueShort', { count: stats.overdue })}
                </em>
              ) : null}
            </div>
            {upcoming.length > 0 ? (
              <ul className="finance-board__list">
                {upcoming.map((entry) => {
                  const label = dueLabel(entry.dueDate);
                  return (
                    <li key={entry.id}>
                      <button
                        type="button"
                        className="finance-board__row"
                        style={{ '--finance-color': FINANCE_DIRECTION_COLORS[entry.direction] } as CSSProperties}
                        disabled={readOnly}
                        onClick={() => openDialog(entry.id)}
                      >
                        <span className="finance-board__avatar" aria-hidden="true">
                          {initialsOf(entry.partyName)}
                        </span>
                        <span className="finance-board__info">
                          <span className="finance-board__party">{entry.partyName}</span>
                          <span className={`finance-board__due is-${label.tone}`}>
                            {displayFinanceDate(entry.dueDate)} · {label.text}
                          </span>
                        </span>
                        <span className="finance-board__amount">
                          {formatMoney(entry.amount - entry.paidTotal, entry.currency)}
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            ) : (
              <p className="finance-board__empty">
                {failed ? detail : ready ? t('finance.widgetEmpty') : t('finance.loading')}
              </p>
            )}
          </div>

          <button
            type="button"
            className="finance-board__open"
            disabled={readOnly}
            onClick={() => openDialog(null)}
          >
            <Wallet size={16} aria-hidden="true" />
            {t('finance.openLedger')}
            {isRtl() ? <ChevronLeft size={15} aria-hidden="true" /> : <ChevronRight size={15} aria-hidden="true" />}
          </button>
        </div>
      ) : (
        <button
          ref={tileRef}
          type="button"
          className="finance-card"
          data-testid="finance-tile"
          disabled={readOnly}
          aria-label={readOnly ? t('finance.tileReadOnly', { count }) : t('finance.openTile', { count })}
          title={detail}
          onClick={() => openDialog(null)}
        >
          <span className="finance-card__top">
            <span className="finance-card__badge" aria-hidden="true">
              <Wallet size={13} />
            </span>
            <span className="finance-card__label">{t('finance.statNet')}</span>
          </span>
          <strong className={`finance-card__net ${netClass}`}>{formatMoney(net, 'IRT')}</strong>
          <span className="finance-card__split">
            <span>
              <i className="is-receivable" aria-hidden="true" />
              <em>{t('finance.statReceivable')}</em>
              <b>{formatMoney(stats.receivable, 'IRT')}</b>
            </span>
            <span>
              <i className="is-payable" aria-hidden="true" />
              <em>{t('finance.statPayable')}</em>
              <b>{formatMoney(stats.payable, 'IRT')}</b>
            </span>
          </span>
          <span className="finance-card__foot">
            {failed ? (
              <em className="is-negative">{t('finance.readError')}</em>
            ) : stats.overdue > 0 ? (
              <em className="is-negative">
                <AlertTriangle size={11} aria-hidden="true" />
                {t('finance.overdueShort', { count: stats.overdue })}
              </em>
            ) : (
              <em>{ready ? t('finance.upcomingShort', { count: upcoming.length }) : t('finance.loading')}</em>
            )}
          </span>
        </button>
      )}

      {dialog}
    </div>
  );
}

/** A contact created straight from the ledger only needs a name to start with. */
function emptyContactDraft(name: string) {
  return {
    name,
    nickname: '',
    personality: 'individual' as const,
    roles: [],
    isInternal: false,
    isFavorite: false,
    isActive: true,
    tags: [],
    photo: '',
    phone: '',
    extension: '',
    organization: '',
    jobTitle: '',
    companyName: '',
    email: '',
    address: '',
    birthday: '',
    categoryId: null,
    contractStatus: '' as const,
    note: '',
    profile: emptyContactProfile()
  };
}