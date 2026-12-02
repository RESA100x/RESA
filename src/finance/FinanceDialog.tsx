import {
  AlertTriangle,
  CalendarDays,
  Check,
  ChevronLeft,
  ChevronRight,
  Pencil,
  Phone,
  Plus,
  Search,
  Trash2,
  UserCircle,
  Wallet,
  X
} from '../components/icons';
import { useId, useState, type CSSProperties, type RefObject } from 'react';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { DatePicker } from '../components/DatePicker';
import { Dialog } from '../components/Dialog';
import { FilterSelect } from '../components/FilterSelect';
import { InfoHint } from '../components/InfoHint';
import { Select } from '../components/Select';
import { t } from '../i18n';
import { isRtl } from '../i18n';
import { toLatinDigits } from '../lib/jalali';
import type { Contact } from '../phonebook/contact-model';
import {
  FINANCE_DIRECTIONS,
  FINANCE_DIRECTION_COLORS,
  FINANCE_ENTRY_TYPES,
  FINANCE_METHODS,
  FINANCE_STATUSES,
  displayFinanceDate,
  dueLabel,
  emptyFinanceEntryDraft,
  emptyPaymentDraft,
  financeDirectionKey,
  financeEntryToDraft,
  financeEntryTypeKey,
  financeMethodKey,
  financeStats,
  financeStatusKey,
  filterFinance,
  formatMoney,
  installmentProgress,
  installmentSchedule,
  paidPercent,
  remainingOf,
  validateFinanceEntryDraft,
  type FinanceDirection,
  type FinanceEntry,
  type FinanceEntryDraft,
  type FinanceEntryType,
  type FinanceFilter,
  type FinancePayment,
  type FinancePaymentDraft
} from './finance-model';
import type { FinanceResource } from './useFinance';
import './finance.css';

type Props = {
  inline?: boolean;
  readOnly?: boolean;
  resource: FinanceResource;
  contacts?: Contact[];
  initialEntryId?: string | null;
  restoreFocusRef?: RefObject<HTMLElement | null>;
  onRetry(): void;
  onCreate(draft: FinanceEntryDraft): Promise<unknown>;
  onUpdate(entry: FinanceEntry, draft: FinanceEntryDraft): Promise<unknown>;
  onDelete(entry: FinanceEntry): Promise<unknown>;
  onAddPayment(entry: FinanceEntry, draft: FinancePaymentDraft): Promise<unknown>;
  onUpdatePayment(payment: FinancePayment, draft: FinancePaymentDraft): Promise<unknown>;
  onDeletePayment(payment: FinancePayment): Promise<unknown>;
  onCreateContact?(name: string): Promise<Contact | null>;
  onClose(): void;
};

type View =
  | { type: 'list' }
  | { type: 'detail'; id: string }
  | { type: 'form'; entry: FinanceEntry | null }
  | { type: 'payment'; entry: FinanceEntry; payment: FinancePayment | null };

function message(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? (error.message as string)
    : t('common.opFailed');
}

function todayIso() {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

function parseAmount(value: string) {
  const digits = toLatinDigits(value).replace(/[^\d]/g, '');
  return digits.length === 0 ? 0 : Number(digits);
}

function parseTags(value: string) {
  return value
    .split(/[,،]/)
    .map((tag) => tag.trim())
    .filter((tag, index, all) => tag.length > 0 && all.indexOf(tag) === index);
}

function groupAmount(value: string) {
  const digits = toLatinDigits(value).replace(/[^\d]/g, '');
  return digits.replace(/\B(?=(\d{3})+(?!\d))/g, '،');
}

/** The "i" beside a label: the hint lives in a tooltip, not under the field. */
function FieldHint({ text }: { text: string }) {
  return <InfoHint text={text} />;
}

function FieldLabel({ text, hint }: { text: string; hint?: string }) {
  return (
    <span className="finance-field__label">
      {text}
      {hint ? <FieldHint text={hint} /> : null}
    </span>
  );
}

function initialsOf(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return '؟';
  if (parts.length === 1) return parts[0].slice(0, 2);
  return `${parts[0][0]}${parts[1][0]}`;
}

function DirectionPill({ direction }: { direction: FinanceDirection }) {
  return (
    <span
      className="finance-pill finance-pill--direction"
      style={{ '--finance-color': FINANCE_DIRECTION_COLORS[direction] } as CSSProperties}
    >
      {t(financeDirectionKey(direction))}
    </span>
  );
}

function DueChip({ date }: { date: string | null }) {
  if (!date) return null;
  const label = dueLabel(date);
  return (
    <span className={`finance-due finance-due--${label.tone}`}>
      <CalendarDays size={13} aria-hidden="true" />
      {displayFinanceDate(date)}
      <em>{label.text}</em>
    </span>
  );
}

export function FinanceDialog({
  inline = false,
  readOnly = false,
  resource,
  contacts = [],
  initialEntryId = null,
  restoreFocusRef,
  onRetry,
  onCreate,
  onUpdate,
  onDelete,
  onAddPayment,
  onUpdatePayment,
  onDeletePayment,
  onCreateContact,
  onClose
}: Props) {
  const titleId = useId();
  const [view, setView] = useState<View>(() =>
    initialEntryId ? { type: 'detail', id: initialEntryId } : { type: 'list' }
  );
  const [filter, setFilter] = useState<FinanceFilter>({
    query: '',
    direction: 'all',
    status: 'all',
    entryType: 'all',
    sort: 'due'
  });
  const [confirmDelete, setConfirmDelete] = useState<FinanceEntry | null>(null);
  const [confirmDeletePayment, setConfirmDeletePayment] = useState<FinancePayment | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const entries = resource.data;
  const stats = financeStats(entries);
  const visible = filterFinance(entries, filter);
  const selected = view.type === 'detail' ? entries.find((entry) => entry.id === view.id) ?? null : null;

  async function removeEntry(entry: FinanceEntry) {
    setBusy(true);
    setError('');
    try {
      await onDelete(entry);
      setConfirmDelete(null);
      setView({ type: 'list' });
    } catch (failure) {
      setConfirmDelete(null);
      setError(message(failure));
    } finally {
      setBusy(false);
    }
  }

  async function removePayment(payment: FinancePayment) {
    setBusy(true);
    setError('');
    try {
      await onDeletePayment(payment);
      setConfirmDeletePayment(null);
      setView({ type: 'detail', id: payment.entryId });
    } catch (failure) {
      setConfirmDeletePayment(null);
      setError(message(failure));
    } finally {
      setBusy(false);
    }
  }

  async function settle(entry: FinanceEntry) {
    const remaining = remainingOf(entry);
    if (remaining <= 0) return;
    setBusy(true);
    setError('');
    try {
      await onAddPayment(entry, { amount: remaining, paidAt: todayIso(), method: 'transfer', note: '' });
      setView({ type: 'detail', id: entry.id });
    } catch (failure) {
      setError(message(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <Dialog
        title={t('finance.title')}
        ariaLabelledBy={titleId}
        inline={inline}
        isTopLayer={!confirmDelete && !confirmDeletePayment}
        restoreFocusRef={restoreFocusRef}
        onRequestClose={onClose}
        className="finance-dialog"
        headerActions={inline ? undefined : (
          <button type="button" aria-label={t('common.close')} className="good-icon-button" onClick={onClose}>
            <X aria-hidden="true" />
          </button>
        )}
      >
        {view.type === 'form' ? (
          <EntryForm
            entry={view.entry}
            contacts={contacts}
            busy={busy}
            error={error}
            onCreateContact={onCreateContact}
            onCancel={() => setView(view.entry ? { type: 'detail', id: view.entry.id } : { type: 'list' })}
            onSubmit={async (draft) => {
              setBusy(true);
              setError('');
              try {
                if (view.entry) {
                  await onUpdate(view.entry, draft);
                  setView({ type: 'detail', id: view.entry.id });
                } else {
                  await onCreate(draft);
                  setView({ type: 'list' });
                }
              } catch (failure) {
                setError(message(failure));
              } finally {
                setBusy(false);
              }
            }}
          />
        ) : view.type === 'payment' ? (
          <PaymentForm
            entry={view.entry}
            payment={view.payment}
            busy={busy}
            error={error}
            onCancel={() => setView({ type: 'detail', id: view.entry.id })}
            onSubmit={async (draft) => {
              setBusy(true);
              setError('');
              try {
                if (view.payment) await onUpdatePayment(view.payment, draft);
                else await onAddPayment(view.entry, draft);
                setView({ type: 'detail', id: view.entry.id });
              } catch (failure) {
                setError(message(failure));
              } finally {
                setBusy(false);
              }
            }}
          />
        ) : view.type === 'detail' && selected ? (
          <EntryDetail
            entry={selected}
            contacts={contacts}
            readOnly={readOnly}
            busy={busy}
            error={error}
            onBack={() => setView({ type: 'list' })}
            onEdit={() => setView({ type: 'form', entry: selected })}
            onDelete={() => setConfirmDelete(selected)}
            onAddPayment={() => setView({ type: 'payment', entry: selected, payment: null })}
            onSettle={() => void settle(selected)}
            onEditPayment={(payment) => setView({ type: 'payment', entry: selected, payment })}
            onDeletePayment={setConfirmDeletePayment}
          />
        ) : (
          <>
            <section className="finance-hero">
              <div className="finance-hero__main">
                <span className="finance-hero__label">{t('finance.statNet')}</span>
                <strong className={stats.net < 0 ? 'is-negative' : 'is-positive'}>
                  {formatMoney(stats.net, 'IRT')}
                </strong>
                <span className="finance-hero__split">
                  {t('finance.heroSplit', {
                    receivable: formatMoney(stats.receivable, 'IRT'),
                    payable: formatMoney(stats.payable, 'IRT')
                  })}
                </span>
              </div>
              <div className="finance-hero__side">
                {stats.overdue > 0 ? (
                  <span className="finance-hero__alert">
                    <AlertTriangle size={15} aria-hidden="true" />
                    {t('finance.heroOverdue', { count: stats.overdue })}
                  </span>
                ) : (
                  <span className="finance-hero__calm">
                    <Check size={15} aria-hidden="true" />
                    {t('finance.heroCalm')}
                  </span>
                )}
                <span className="finance-hero__count">{t('finance.count', { count: entries.length })}</span>
              </div>
            </section>

            <div className="finance-toolbar">
              <label className="finance-search">
                <Search aria-hidden="true" />
                <input
                  type="search"
                  value={filter.query}
                  placeholder={t('finance.searchPlaceholder')}
                  aria-label={t('finance.searchPlaceholder')}
                  onChange={(event) => setFilter((current) => ({ ...current, query: event.target.value }))}
                />
              </label>
              <button
                type="button"
                className="good-button good-button--primary"
                disabled={readOnly}
                onClick={() => setView({ type: 'form', entry: null })}
              >
                <Plus aria-hidden="true" />
                {t('finance.addEntry')}
              </button>
            </div>

            <div className="finance-seg" role="group" aria-label={t('finance.filterDirection')}>
              {(['all', ...FINANCE_DIRECTIONS] as const).map((value) => {
                const count =
                  value === 'all'
                    ? entries.length
                    : entries.filter((entry) => entry.direction === value).length;
                return (
                  <button
                    key={value}
                    type="button"
                    className={filter.direction === value ? 'is-active' : undefined}
                    aria-pressed={filter.direction === value}
                    onClick={() => setFilter((current) => ({ ...current, direction: value }))}
                  >
                    {value === 'all' ? (
                      <Wallet size={15} aria-hidden="true" />
                    ) : (
                      <span
                        className="finance-seg__dot"
                        style={{ background: FINANCE_DIRECTION_COLORS[value] }}
                        aria-hidden="true"
                      />
                    )}
                    {value === 'all' ? t('finance.filterAll') : t(financeDirectionKey(value))}
                    <em>{count}</em>
                  </button>
                );
              })}
            </div>

            <div className="finance-filters">
              <FilterSelect
                label={t('finance.filterType')}
                ariaLabel={t('finance.filterType')}
                value={filter.entryType}
                onChange={(value) =>
                  setFilter((current) => ({ ...current, entryType: value as FinanceFilter['entryType'] }))
                }
                options={[
                  { value: 'all', label: t('finance.filterAll') },
                  ...FINANCE_ENTRY_TYPES.map((type) => ({
                    value: type,
                    label: t(financeEntryTypeKey(type))
                  }))
                ]}
              />
              <FilterSelect
                label={t('finance.filterStatus')}
                ariaLabel={t('finance.filterStatus')}
                value={filter.status}
                onChange={(value) =>
                  setFilter((current) => ({ ...current, status: value as FinanceFilter['status'] }))
                }
                options={[
                  { value: 'all', label: t('finance.filterAll') },
                  ...FINANCE_STATUSES.map((status) => ({
                    value: status,
                    label: t(financeStatusKey(status))
                  }))
                ]}
              />
              <FilterSelect
                label={t('finance.sortBy')}
                ariaLabel={t('finance.sortBy')}
                value={filter.sort}
                onChange={(value) => setFilter((current) => ({ ...current, sort: value as FinanceFilter['sort'] }))}
                options={[
                  { value: 'due', label: t('finance.sortDue') },
                  { value: 'remaining', label: t('finance.sortRemaining') },
                  { value: 'amount', label: t('finance.sortAmount') },
                  { value: 'updated', label: t('finance.sortUpdated') }
                ]}
              />
            </div>

            {error ? <p className="finance-error" role="alert">{error}</p> : null}
            {resource.status === 'error' ? (
              <div className="finance-notice" role="alert">
                <span>{resource.message ?? t('finance.readError')}</span>
                <button type="button" className="good-button" onClick={onRetry}>
                  {t('common.retry')}
                </button>
              </div>
            ) : null}

            {resource.status === 'loading' && entries.length === 0 ? (
              <p className="finance-empty">{t('finance.loading')}</p>
            ) : visible.length === 0 ? (
              <div className="finance-empty">
                <Wallet size={34} aria-hidden="true" />
                <p>{entries.length === 0 ? t('finance.empty') : t('finance.noResults')}</p>
                {entries.length === 0 ? (
                  <button
                    type="button"
                    className="good-button good-button--primary"
                    disabled={readOnly}
                    onClick={() => setView({ type: 'form', entry: null })}
                  >
                    {t('finance.addFirst')}
                  </button>
                ) : null}
              </div>
            ) : (
              <ul className="finance-list">
                {visible.map((entry) => {
                  const remaining = remainingOf(entry);
                  const progress = installmentProgress(entry);
                  return (
                    <li key={entry.id}>
                      <button
                        type="button"
                        className="finance-row"
                        style={{ '--finance-color': FINANCE_DIRECTION_COLORS[entry.direction] } as CSSProperties}
                        onClick={() => setView({ type: 'detail', id: entry.id })}
                      >
                        <span className="finance-avatar" aria-hidden="true">{initialsOf(entry.partyName)}</span>
                        <span className="finance-row__body">
                          <span className="finance-row__head">
                            <span className="finance-row__party">{entry.partyName}</span>
                            <span className="finance-row__amount">{formatMoney(remaining, entry.currency)}</span>
                          </span>
                          <span className="finance-row__title">
                            {entry.title || t(financeDirectionKey(entry.direction))}
                          </span>
                          <span className="finance-row__meta">
                            <span className={`finance-pill finance-pill--${entry.status}`}>
                              {t(financeStatusKey(entry.status))}
                            </span>
                            <DirectionPill direction={entry.direction} />
                            {progress ? (
                              <span className="finance-row__instalments">
                                {t('finance.instalmentBadge', {
                                  paid: progress.paid,
                                  count: progress.count
                                })}
                              </span>
                            ) : null}
                            {entry.dueDate ? <DueChip date={entry.dueDate} /> : null}
                          </span>
                          <span className="finance-row__bar" aria-hidden="true">
                            <span style={{ width: `${paidPercent(entry)}%` }} />
                          </span>
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </>
        )}
      </Dialog>

      {confirmDelete ? (
        <ConfirmDialog
          title={t('finance.confirmDelete.title')}
          description={t('finance.confirmDelete.body', { party: confirmDelete.partyName })}
          tone="danger"
          confirmLabel={t('common.delete')}
          busyLabel={t('common.saving')}
          busy={busy}
          isTopLayer
          onCancel={() => setConfirmDelete(null)}
          onConfirm={() => void removeEntry(confirmDelete)}
        />
      ) : null}

      {confirmDeletePayment ? (
        <ConfirmDialog
          title={t('finance.confirmDeletePayment.title')}
          description={t('finance.confirmDeletePayment.body')}
          tone="danger"
          confirmLabel={t('common.delete')}
          busyLabel={t('common.saving')}
          busy={busy}
          isTopLayer
          onCancel={() => setConfirmDeletePayment(null)}
          onConfirm={() => void removePayment(confirmDeletePayment)}
        />
      ) : null}
    </>
  );
}
function EntryDetail({
  entry,
  contacts,
  readOnly,
  busy,
  error,
  onBack,
  onEdit,
  onDelete,
  onAddPayment,
  onSettle,
  onEditPayment,
  onDeletePayment
}: {
  entry: FinanceEntry;
  contacts: Contact[];
  readOnly: boolean;
  busy: boolean;
  error: string;
  onBack(): void;
  onEdit(): void;
  onDelete(): void;
  onAddPayment(): void;
  onSettle(): void;
  onEditPayment(payment: FinancePayment): void;
  onDeletePayment(payment: FinancePayment): void;
}) {
  const remaining = remainingOf(entry);
  const progress = installmentProgress(entry);
  const schedule = installmentSchedule(entry);
  const contact = entry.contactId ? contacts.find((row) => row.id === entry.contactId) ?? null : null;

  return (
    <div className="finance-detail">
      <button type="button" className="finance-back" onClick={onBack}>
        {isRtl() ? <ChevronRight aria-hidden="true" /> : <ChevronLeft aria-hidden="true" />}
        {t('finance.backToList')}
      </button>

      <header className="finance-detail__head">
        <span className="finance-avatar finance-avatar--large" aria-hidden="true">
          {initialsOf(entry.partyName)}
        </span>
        <div className="finance-detail__identity">
          <h3>{entry.partyName}</h3>
          <p>{entry.title || t(financeDirectionKey(entry.direction))}</p>
          <div className="finance-detail__pills">
            <span className={`finance-pill finance-pill--${entry.status}`}>{t(financeStatusKey(entry.status))}</span>
            <DirectionPill direction={entry.direction} />
            <span className="finance-pill finance-pill--muted">{t(financeEntryTypeKey(entry.entryType))}</span>
          </div>
        </div>
      </header>

      <div className="finance-amounts">
        <div className="finance-amounts__remaining">
          <span>{t('finance.amountRemaining')}</span>
          <strong>{formatMoney(remaining, entry.currency)}</strong>
        </div>
        <div>
          <span>{t('finance.amountTotal')}</span>
          <strong>{formatMoney(entry.amount, entry.currency)}</strong>
        </div>
        <div>
          <span>{t('finance.amountPaid')}</span>
          <strong>{formatMoney(entry.paidTotal, entry.currency)}</strong>
        </div>
      </div>
      <div className="finance-progress" aria-hidden="true">
        <span style={{ width: `${paidPercent(entry)}%` }} />
      </div>
      {progress ? (
        <p className="finance-progress__label">
          {t('finance.instalmentProgress', { paid: progress.paid, count: progress.count })}
        </p>
      ) : null}

      <dl className="finance-detail__meta">
        <div>
          <dt>{t('finance.issueDate')}</dt>
          <dd>{displayFinanceDate(entry.issueDate)}</dd>
        </div>
        {entry.dueDate ? (
          <div>
            <dt>{entry.entryType === 'loan' ? t('finance.firstInstalment') : t('finance.dueDate')}</dt>
            <dd>{displayFinanceDate(entry.dueDate)}</dd>
          </div>
        ) : null}
        {entry.entryType === 'loan' ? (
          <div>
            <dt>{t('finance.instalmentAmount')}</dt>
            <dd>{formatMoney(entry.installmentAmount ?? 0, entry.currency)}</dd>
          </div>
        ) : null}
        {contact ? (
          <div>
            <dt>{t('finance.form.contact')}</dt>
            <dd className="finance-detail__contact">
              <UserCircle size={15} aria-hidden="true" />
              {contact.name}
              {contact.phone ? (
                <a href={`tel:${contact.phone}`} className="finance-detail__phone">
                  <Phone size={13} aria-hidden="true" />
                  {contact.phone}
                </a>
              ) : null}
            </dd>
          </div>
        ) : null}
      </dl>

      {entry.notes ? <div className="finance-detail__notes">{entry.notes}</div> : null}
      {entry.tags.length > 0 ? (
        <div className="finance-detail__tags">
          {entry.tags.map((tag) => (
            <span key={tag} className="finance-tag">#{tag}</span>
          ))}
        </div>
      ) : null}

      {schedule.length > 0 ? (
        <section className="finance-schedule">
          <header>
            <h4>{t('finance.schedule.title')}</h4>
            <span>{t('finance.schedule.hint')}</span>
          </header>
          <ul>
            {schedule.map((row) => (
              <li key={row.index} className={`finance-schedule__row is-${row.status}`}>
                <span className="finance-schedule__index">
                  {t('finance.schedule.instalment', { index: row.index })}
                </span>
                <span className="finance-schedule__date">{displayFinanceDate(row.dueDate)}</span>
                <span className="finance-schedule__amount">{formatMoney(row.amount, entry.currency)}</span>
                <span className="finance-schedule__state">
                  {t(`finance.schedule.state.${row.status}`)}
                </span>
              </li>
            ))}
          </ul>
        </section>
      ) : null}

      <section className="finance-payments">
        <header>
          <h4>{t('finance.payments.title')}</h4>
          {!readOnly && entry.status !== 'settled' ? (
            <div className="finance-payments__actions">
              <button type="button" className="good-button" disabled={busy} onClick={onSettle}>
                <Check aria-hidden="true" />
                {t('finance.settleAll')}
              </button>
              <button type="button" className="good-button" disabled={busy} onClick={onAddPayment}>
                <Plus aria-hidden="true" />
                {t('finance.payments.add')}
              </button>
            </div>
          ) : null}
        </header>
        {entry.payments.length === 0 ? (
          <p className="finance-payments__empty">{t('finance.payments.empty')}</p>
        ) : (
          <ul>
            {entry.payments.map((payment) => (
              <li key={payment.id}>
                <div className="finance-payment__main">
                  <strong>{formatMoney(payment.amount, entry.currency)}</strong>
                  <span>
                    {displayFinanceDate(payment.paidAt)} · {t(financeMethodKey(payment.method))}
                  </span>
                  {payment.note ? <span className="finance-payment__note">{payment.note}</span> : null}
                </div>
                {!readOnly ? (
                  <div className="finance-payment__actions">
                    <button
                      type="button"
                      className="good-icon-button"
                      aria-label={t('finance.payments.edit')}
                      disabled={busy}
                      onClick={() => onEditPayment(payment)}
                    >
                      <Pencil aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      className="good-icon-button"
                      aria-label={t('finance.payments.delete')}
                      disabled={busy}
                      onClick={() => onDeletePayment(payment)}
                    >
                      <Trash2 aria-hidden="true" />
                    </button>
                  </div>
                ) : null}
              </li>
            ))}
          </ul>
        )}
      </section>

      {error ? <p className="finance-error" role="alert">{error}</p> : null}

      {!readOnly ? (
        <div className="finance-detail__actions">
          <button type="button" className="good-button" disabled={busy} onClick={onEdit}>
            <Pencil aria-hidden="true" />
            {t('finance.editEntry')}
          </button>
          <button type="button" className="good-button good-button--danger" disabled={busy} onClick={onDelete}>
            <Trash2 aria-hidden="true" />
            {t('common.delete')}
          </button>
        </div>
      ) : null}
    </div>
  );
}

function PartyPicker({
  value,
  contactId,
  contacts,
  disabled,
  invalid,
  onChange,
  onCreateContact
}: {
  value: string;
  contactId: string | null;
  contacts: Contact[];
  disabled: boolean;
  invalid: boolean;
  onChange(patch: { partyName?: string; contactId?: string | null }): void;
  onCreateContact?(name: string): Promise<Contact | null>;
}) {
  const [open, setOpen] = useState(false);
  const [adding, setAdding] = useState(false);
  const [addError, setAddError] = useState('');
  const needle = value.trim().toLocaleLowerCase();
  const matches = needle.length === 0
    ? []
    : contacts
        .filter((contact) =>
          `${contact.name} ${contact.phone} ${contact.nickname}`.toLocaleLowerCase().includes(needle)
        )
        .slice(0, 6);
  const exact = contacts.some((contact) => contact.name.trim() === value.trim());
  const linked = contactId ? contacts.find((contact) => contact.id === contactId) ?? null : null;

  async function add() {
    if (!onCreateContact || adding) return;
    const name = value.trim();
    if (name.length === 0) return;
    setAdding(true);
    setAddError('');
    try {
      const created = await onCreateContact(name);
      if (created) onChange({ partyName: created.name, contactId: created.id });
      setOpen(false);
    } catch {
      setAddError(t('finance.form.addContactFailed'));
    } finally {
      setAdding(false);
    }
  }

  return (
    <div className="finance-field finance-party">
      <FieldLabel text={t('finance.form.party')} hint={t('finance.form.partyHint')} />
      <input
        type="text"
        value={value}
        autoFocus
        disabled={disabled}
        aria-invalid={invalid || undefined}
        placeholder={t('finance.form.partyPlaceholder')}
        onFocus={() => setOpen(true)}
        onBlur={() => window.setTimeout(() => setOpen(false), 120)}
        onChange={(event) => onChange({ partyName: event.target.value, contactId: null })}
      />
      {invalid ? <em className="finance-field__error">{t('finance.form.errorParty')}</em> : null}
      {linked && !open ? (
        <span className="finance-party__linked">
          <UserCircle size={14} aria-hidden="true" />
          {t('finance.form.linkedContact', { name: linked.name })}
        </span>
      ) : null}
      {open ? (
        <div className="finance-party__menu" role="listbox" aria-label={t('finance.form.contact')}>
          {matches.map((contact) => (
            <button
              key={contact.id}
              type="button"
              role="option"
              aria-selected={contact.id === contactId}
              className="finance-party__option"
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                onChange({ partyName: contact.name, contactId: contact.id });
                setOpen(false);
              }}
            >
              <UserCircle size={15} aria-hidden="true" />
              <span>{contact.name}</span>
              {contact.phone ? <em dir="ltr">{contact.phone}</em> : null}
            </button>
          ))}
          {needle.length > 0 && !exact && onCreateContact ? (
            <button
              type="button"
              className="finance-party__add"
              disabled={adding}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => void add()}
            >
              <Plus size={15} aria-hidden="true" />
              {adding
                ? t('common.saving')
                : t('finance.form.addContact', { name: value.trim() })}
            </button>
          ) : null}
          {needle.length === 0 ? (
            <p className="finance-party__empty">{t('finance.form.partyFree')}</p>
          ) : null}
          {addError ? <p className="finance-party__error">{addError}</p> : null}
        </div>
      ) : null}
    </div>
  );
}

function EntryForm({
  entry,
  contacts,
  busy,
  error,
  onCreateContact,
  onCancel,
  onSubmit
}: {
  entry: FinanceEntry | null;
  contacts: Contact[];
  busy: boolean;
  error: string;
  onCreateContact?(name: string): Promise<Contact | null>;
  onCancel(): void;
  onSubmit(draft: FinanceEntryDraft): void | Promise<void>;
}) {
  const [form, setForm] = useState<FinanceEntryDraft>(() =>
    entry ? financeEntryToDraft(entry) : emptyFinanceEntryDraft()
  );
  const [amountText, setAmountText] = useState(() => (entry ? String(entry.amount) : ''));
  const [instalmentText, setInstalmentText] = useState(() =>
    entry?.installmentAmount ? String(entry.installmentAmount) : ''
  );
  const [countText, setCountText] = useState(() =>
    entry?.installmentCount ? String(entry.installmentCount) : ''
  );
  const [tagsText, setTagsText] = useState(() => (entry ? entry.tags.join('، ') : ''));
  const [errors, setErrors] = useState<{ partyName?: boolean; amount?: boolean; installments?: boolean }>({});
  const [openPicker, setOpenPicker] = useState('');
  const baseId = useId();

  const amount = parseAmount(amountText);
  const count = parseAmount(countText);
  const per = parseAmount(instalmentText);
  const planTotal = count * per;
  const isLoan = form.entryType === 'loan';

  const update = (patch: Partial<FinanceEntryDraft>) => setForm((current) => ({ ...current, ...patch }));
  const picker = (id: string) => ({
    open: openPicker === id,
    onOpenChange: (open: boolean) => setOpenPicker(open ? id : '')
  });

  function submit() {
    const draft: FinanceEntryDraft = {
      ...form,
      amount,
      installmentCount: isLoan ? count : null,
      installmentAmount: isLoan ? per : null,
      tags: parseTags(tagsText)
    };
    const found = validateFinanceEntryDraft(draft);
    setErrors(found);
    if (Object.keys(found).length > 0) return;
    void onSubmit(draft);
  }

  return (
    <form
      className="finance-form"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <div className="finance-form__head">
        <button type="button" className="finance-back" onClick={onCancel}>
          {isRtl() ? <ChevronRight aria-hidden="true" /> : <ChevronLeft aria-hidden="true" />}
          {t('finance.backToList')}
        </button>
        <h3>{entry ? t('finance.form.editTitle') : t('finance.form.createTitle')}</h3>
      </div>

      <div className="finance-choice" role="group" aria-label={t('finance.form.direction')}>
        {FINANCE_DIRECTIONS.map((direction) => (
          <button
            key={direction}
            type="button"
            className={`finance-choice__card${form.direction === direction ? ' is-active' : ''}`}
            style={{ '--finance-color': FINANCE_DIRECTION_COLORS[direction] } as CSSProperties}
            aria-pressed={form.direction === direction}
            onClick={() => update({ direction })}
          >
            <span className="finance-choice__dot" aria-hidden="true" />
            <span>
              <strong>{t(financeDirectionKey(direction))}</strong>
              <em>
                {direction === 'receivable'
                  ? t('finance.form.directionReceivableHint')
                  : t('finance.form.directionPayableHint')}
              </em>
            </span>
          </button>
        ))}
      </div>

      <div className="finance-form__grid">
        <PartyPicker
          value={form.partyName}
          contactId={form.contactId}
          contacts={contacts}
          disabled={busy}
          invalid={Boolean(errors.partyName)}
          onCreateContact={onCreateContact}
          onChange={(patch) => update(patch)}
        />
        <label className="finance-field">
          <FieldLabel text={t('finance.form.amount')} hint={t('finance.form.amountHint')} />
          <input
            type="text"
            inputMode="numeric"
            dir="ltr"
            value={amountText}
            aria-invalid={errors.amount || undefined}
            placeholder="0"
            onChange={(event) => setAmountText(event.target.value)}
            onBlur={() => setAmountText((current) => groupAmount(current))}
          />
          {errors.amount ? <em className="finance-field__error">{t('finance.form.errorAmount')}</em> : null}
        </label>
        <label className="finance-field">
          <span className="finance-field__label">{t('finance.form.title')}</span>
          <input
            type="text"
            value={form.title}
            placeholder={t('finance.form.titlePlaceholder')}
            onChange={(event) => update({ title: event.target.value })}
          />
        </label>
        <Select
          id={`${baseId}-type`}
          label={t('finance.form.entryType')}
          value={form.entryType}
          onChange={(value) => update({ entryType: value as FinanceEntryType })}
          options={FINANCE_ENTRY_TYPES.map((type) => ({
            value: type,
            label: t(financeEntryTypeKey(type))
          }))}
        />
        <DatePicker
          id={`${baseId}-issue`}
          label={t('finance.form.issueDate')}
          value={form.issueDate ?? ''}
          {...picker('issue')}
          onChange={(value) => update({ issueDate: value || null })}
        />
        <DatePicker
          id={`${baseId}-due`}
          label={isLoan ? t('finance.form.firstInstalment') : t('finance.form.dueDate')}
          value={form.dueDate ?? ''}
          {...picker('due')}
          onChange={(value) => update({ dueDate: value || null })}
        />
      </div>

      {isLoan ? (
        <div className="finance-plan">
          <div className="finance-plan__fields">
            <label className="finance-field">
              <FieldLabel text={t('finance.form.instalmentCount')} hint={t('finance.form.instalmentCountHint')} />
              <input
                type="text"
                inputMode="numeric"
                dir="ltr"
                value={countText}
                placeholder="12"
                onChange={(event) => setCountText(event.target.value)}
              />
            </label>
            <label className="finance-field">
              <FieldLabel text={t('finance.form.instalmentAmount')} hint={t('finance.form.instalmentAmountHint')} />
              <input
                type="text"
                inputMode="numeric"
                dir="ltr"
                value={instalmentText}
                placeholder="0"
                onChange={(event) => setInstalmentText(event.target.value)}
                onBlur={() => setInstalmentText((current) => groupAmount(current))}
              />
            </label>
          </div>
          <div className="finance-plan__summary">
            <span>{t('finance.form.planTotal', { amount: formatMoney(planTotal, 'IRT') })}</span>
            {planTotal > 0 && planTotal !== amount ? (
              <button
                type="button"
                className="finance-plan__apply"
                onClick={() => setAmountText(String(planTotal))}
              >
                {t('finance.form.applyPlanTotal')}
              </button>
            ) : null}
          </div>
          {errors.installments ? (
            <em className="finance-field__error">{t('finance.form.errorInstalments')}</em>
          ) : null}
        </div>
      ) : null}

      <label className="finance-field">
        <span className="finance-field__label">{t('finance.form.notes')}</span>
        <textarea
          rows={3}
          value={form.notes}
          placeholder={t('finance.form.notesPlaceholder')}
          onChange={(event) => update({ notes: event.target.value })}
        />
      </label>

      <label className="finance-field">
        <span className="finance-field__label">{t('finance.form.tags')}</span>
        <input
          type="text"
          value={tagsText}
          placeholder={t('finance.form.tagsPlaceholder')}
          onChange={(event) => setTagsText(event.target.value)}
        />
      </label>

      {error ? <p className="finance-error" role="alert">{error}</p> : null}

      <div className="finance-form__actions">
        <button type="button" className="good-button" disabled={busy} onClick={onCancel}>
          {t('common.cancel')}
        </button>
        <button type="submit" className="good-button good-button--primary" disabled={busy}>
          {busy ? t('common.saving') : t('common.save')}
        </button>
      </div>
    </form>
  );
}

function PaymentForm({
  entry,
  payment,
  busy,
  error,
  onCancel,
  onSubmit
}: {
  entry: FinanceEntry;
  payment: FinancePayment | null;
  busy: boolean;
  error: string;
  onCancel(): void;
  onSubmit(draft: FinancePaymentDraft): void | Promise<void>;
}) {
  const remaining = remainingOf(entry) + (payment ? payment.amount : 0);
  const [amountText, setAmountText] = useState(() =>
    payment ? String(payment.amount) : remaining > 0 ? String(remaining) : ''
  );
  const [draft, setDraft] = useState<FinancePaymentDraft>(() =>
    payment
      ? { amount: payment.amount, paidAt: payment.paidAt, method: payment.method, note: payment.note }
      : emptyPaymentDraft(remaining)
  );
  const [amountError, setAmountError] = useState(false);
  const [openPicker, setOpenPicker] = useState('');
  const baseId = useId();

  const update = (patch: Partial<FinancePaymentDraft>) => setDraft((current) => ({ ...current, ...patch }));

  function submit() {
    const amount = parseAmount(amountText);
    if (amount <= 0 || amount > remaining) {
      setAmountError(true);
      return;
    }
    setAmountError(false);
    void onSubmit({ ...draft, amount });
  }

  return (
    <form
      className="finance-form"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <div className="finance-form__head">
        <button type="button" className="finance-back" onClick={onCancel}>
          {isRtl() ? <ChevronRight aria-hidden="true" /> : <ChevronLeft aria-hidden="true" />}
          {t('finance.payments.back')}
        </button>
        <h3>{payment ? t('finance.payments.editTitle') : t('finance.payments.addTitle')}</h3>
      </div>
      <p className="finance-payment__context">
        {entry.partyName} · {t('finance.payments.remaining', { amount: formatMoney(remaining, entry.currency) })}
      </p>
      <div className="finance-form__grid">
        <label className="finance-field">
          <span className="finance-field__label">{t('finance.payments.amount')}</span>
          <input
            type="text"
            inputMode="numeric"
            dir="ltr"
            autoFocus
            value={amountText}
            aria-invalid={amountError || undefined}
            onChange={(event) => setAmountText(event.target.value)}
            onBlur={() => setAmountText((current) => groupAmount(current))}
          />
          {amountError ? <em className="finance-field__error">{t('finance.payments.errorAmount')}</em> : null}
        </label>
        <DatePicker
          id={`${baseId}-paid`}
          label={t('finance.payments.date')}
          value={draft.paidAt ?? todayIso()}
          open={openPicker === 'paid'}
          onOpenChange={(open) => setOpenPicker(open ? 'paid' : '')}
          onChange={(value) => update({ paidAt: value || null })}
        />
        <Select
          id={`${baseId}-method`}
          label={t('finance.payments.method')}
          value={draft.method}
          onChange={(value) => update({ method: value as FinancePaymentDraft['method'] })}
          options={FINANCE_METHODS.map((method) => ({ value: method, label: t(financeMethodKey(method)) }))}
        />
      </div>
      <label className="finance-field">
        <span className="finance-field__label">{t('finance.payments.note')}</span>
        <input
          type="text"
          value={draft.note}
          placeholder={t('finance.payments.notePlaceholder')}
          onChange={(event) => update({ note: event.target.value })}
        />
      </label>
      {error ? <p className="finance-error" role="alert">{error}</p> : null}
      <div className="finance-form__actions">
        <button type="button" className="good-button" disabled={busy} onClick={onCancel}>
          {t('common.cancel')}
        </button>
        <button type="submit" className="good-button good-button--primary" disabled={busy}>
          {busy ? t('common.saving') : t('common.save')}
        </button>
      </div>
    </form>
  );
}
