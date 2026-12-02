import { formatNumber, t } from '../i18n';
import { formatDisplayDate, usesJalaliCalendar } from '../lib/calendar-system';
import { fromJalali, jalaliMonthLength, toJalali } from '../lib/jalali';
import type { HexColor } from '../lib/color';

export const FINANCE_DIRECTIONS = ['receivable', 'payable'] as const;
export type FinanceDirection = (typeof FINANCE_DIRECTIONS)[number];

/** A one-off amount, or a loan paid back in monthly instalments. */
export const FINANCE_ENTRY_TYPES = ['simple', 'loan'] as const;
export type FinanceEntryType = (typeof FINANCE_ENTRY_TYPES)[number];

export const FINANCE_METHODS = ['cash', 'card', 'transfer', 'cheque', 'other'] as const;
export type FinanceMethod = (typeof FINANCE_METHODS)[number];

export const FINANCE_STATUSES = ['open', 'partial', 'overdue', 'settled'] as const;
export type FinanceStatus = (typeof FINANCE_STATUSES)[number];

export type FinancePayment = {
  id: string;
  entryId: string;
  amount: number;
  paidAt: string;
  method: FinanceMethod;
  note: string;
  createdAt: string;
  updatedAt: string;
};

export type FinanceEntry = {
  id: string;
  direction: FinanceDirection;
  entryType: FinanceEntryType;
  partyName: string;
  contactId: string | null;
  title: string;
  amount: number;
  currency: string;
  issueDate: string;
  dueDate: string | null;
  installmentCount: number | null;
  installmentAmount: number | null;
  notes: string;
  tags: string[];
  paidTotal: number;
  paymentCount: number;
  status: FinanceStatus;
  createdAt: string;
  updatedAt: string;
  payments: FinancePayment[];
};

export type FinanceEntryDraft = {
  direction: FinanceDirection;
  entryType: FinanceEntryType;
  partyName: string;
  contactId: string | null;
  title: string;
  amount: number;
  currency: string;
  issueDate: string | null;
  dueDate: string | null;
  installmentCount: number | null;
  installmentAmount: number | null;
  notes: string;
  tags: string[];
};

export type FinancePaymentDraft = {
  amount: number;
  paidAt: string | null;
  method: FinanceMethod;
  note: string;
};

export const FINANCE_DIRECTION_COLORS: Record<FinanceDirection, HexColor> = {
  receivable: '#3FAE7A',
  payable: '#E06C75'
};

export const FINANCE_DIRECTION_TINTS: Record<FinanceDirection, string> = {
  receivable: 'linear-gradient(150deg, #e8f8ef 0%, #cdeedd 100%)',
  payable: 'linear-gradient(150deg, #fdeeee 0%, #f8d9d9 100%)'
};

export function emptyFinanceEntryDraft(): FinanceEntryDraft {
  return {
    direction: 'receivable',
    entryType: 'simple',
    partyName: '',
    contactId: null,
    title: '',
    amount: 0,
    currency: 'IRT',
    issueDate: null,
    dueDate: null,
    installmentCount: null,
    installmentAmount: null,
    notes: '',
    tags: []
  };
}

export function financeEntryToDraft(entry: FinanceEntry): FinanceEntryDraft {
  return {
    direction: entry.direction,
    entryType: entry.entryType,
    partyName: entry.partyName,
    contactId: entry.contactId,
    title: entry.title,
    amount: entry.amount,
    currency: entry.currency,
    issueDate: entry.issueDate,
    dueDate: entry.dueDate,
    installmentCount: entry.installmentCount,
    installmentAmount: entry.installmentAmount,
    notes: entry.notes,
    tags: [...entry.tags]
  };
}

export function emptyPaymentDraft(remaining: number): FinancePaymentDraft {
  return {
    amount: remaining > 0 ? remaining : 0,
    paidAt: null,
    method: 'transfer',
    note: ''
  };
}

export function financeDirectionKey(direction: FinanceDirection) {
  return `finance.direction.${direction}`;
}

export function financeStatusKey(status: FinanceStatus) {
  return `finance.status.${status}`;
}

export function financeMethodKey(method: FinanceMethod) {
  return `finance.method.${method}`;
}

export function financeEntryTypeKey(type: FinanceEntryType) {
  return `finance.entryType.${type}`;
}

export function remainingOf(entry: Pick<FinanceEntry, 'amount' | 'paidTotal'>) {
  return Math.max(0, entry.amount - entry.paidTotal);
}

export function paidPercent(entry: Pick<FinanceEntry, 'amount' | 'paidTotal'>) {
  if (entry.amount <= 0) return 0;
  return Math.min(100, Math.round((entry.paidTotal / entry.amount) * 100));
}

export function formatMoney(amount: number, currency: string) {
  const value = formatNumber(Math.abs(amount));
  const signed = amount < 0 ? `-${value}` : value;
  if (currency === 'IRT') return t('finance.toman', { amount: signed });
  return `${signed} ${currency}`;
}

export function displayFinanceDate(iso: string | null): string {
  if (!iso) return '';
  const [year, month, day] = iso.slice(0, 10).split('-').map(Number);
  if (!year || !month || !day) return iso;
  return formatDisplayDate(new Date(year, month - 1, day), 'short');
}

function pad(value: number) {
  return String(value).padStart(2, '0');
}

function isoOf(date: Date) {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/**
 * Instalments are monthly in the calendar the user reads, so a Jalali schedule
 * keeps the same day of the month instead of drifting by a day or two.
 */
export function addMonthsIso(iso: string, months: number): string {
  const [year, month, day] = iso.slice(0, 10).split('-').map(Number);
  if (!year || !month || !day) return iso;
  if (usesJalaliCalendar()) {
    const jalali = toJalali(new Date(year, month - 1, day));
    const total = jalali.year * 12 + (jalali.month - 1) + months;
    const nextYear = Math.floor(total / 12);
    const nextMonth = (total % 12) + 1;
    const nextDay = Math.min(jalali.day, jalaliMonthLength(nextYear, nextMonth));
    return isoOf(fromJalali(nextYear, nextMonth, nextDay));
  }
  const total = year * 12 + (month - 1) + months;
  const nextYear = Math.floor(total / 12);
  const nextMonth = (total % 12) + 1;
  const lastDay = new Date(nextYear, nextMonth, 0).getDate();
  return `${nextYear}-${pad(nextMonth)}-${pad(Math.min(day, lastDay))}`;
}

export type Installment = {
  index: number;
  dueDate: string;
  amount: number;
  status: 'paid' | 'next' | 'pending' | 'overdue';
};

/** The schedule is derived from the paid total, so it can never disagree with it. */
export function installmentSchedule(entry: FinanceEntry): Installment[] {
  const count = entry.installmentCount ?? 0;
  const amount = entry.installmentAmount ?? 0;
  if (entry.entryType !== 'loan' || count <= 0 || amount <= 0 || !entry.dueDate) return [];
  const today = isoOf(new Date());
  const rows: Installment[] = [];
  let nextMarked = false;
  for (let index = 1; index <= count; index += 1) {
    const dueDate = addMonthsIso(entry.dueDate, index - 1);
    const covered = entry.paidTotal >= amount * index;
    let status: Installment['status'] = 'pending';
    if (covered) status = 'paid';
    else if (dueDate < today) status = 'overdue';
    else if (!nextMarked) {
      status = 'next';
      nextMarked = true;
    }
    rows.push({ index, dueDate, amount, status });
  }
  return rows;
}

export function installmentProgress(entry: FinanceEntry): { paid: number; count: number } | null {
  if (entry.entryType !== 'loan') return null;
  const count = entry.installmentCount ?? 0;
  const amount = entry.installmentAmount ?? 0;
  if (count <= 0 || amount <= 0) return null;
  return { paid: Math.min(count, Math.floor(entry.paidTotal / amount)), count };
}

/** Whole days from today to an ISO date; negative when the date has passed. */
export function daysUntil(iso: string | null): number | null {
  if (!iso) return null;
  const [year, month, day] = iso.slice(0, 10).split('-').map(Number);
  if (!year || !month || !day) return null;
  const target = new Date(year, month - 1, day);
  const now = new Date();
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  return Math.round((target.getTime() - start.getTime()) / 86400000);
}

export function dueLabel(iso: string | null): { text: string; tone: 'past' | 'soon' | 'later' | 'none' } {
  const days = daysUntil(iso);
  if (days === null) return { text: '', tone: 'none' };
  if (days < 0) return { text: t('finance.dueDaysAgo', { days: formatNumber(Math.abs(days)) }), tone: 'past' };
  if (days === 0) return { text: t('finance.dueToday'), tone: 'soon' };
  if (days <= 7) return { text: t('finance.dueInDays', { days: formatNumber(days) }), tone: 'soon' };
  return { text: t('finance.dueInDays', { days: formatNumber(days) }), tone: 'later' };
}

export type FinanceFilter = {
  query: string;
  direction: FinanceDirection | 'all';
  status: FinanceStatus | 'all';
  entryType: FinanceEntryType | 'all';
  sort: 'due' | 'updated' | 'amount' | 'remaining';
};

function searchable(entry: FinanceEntry) {
  return [entry.partyName, entry.title, entry.notes, ...entry.tags].join(' ').toLocaleLowerCase();
}

export function filterFinance(entries: FinanceEntry[], filter: FinanceFilter): FinanceEntry[] {
  const needle = filter.query.trim().toLocaleLowerCase();
  const rows = entries.filter(
    (entry) =>
      (needle.length === 0 || searchable(entry).includes(needle)) &&
      (filter.direction === 'all' || entry.direction === filter.direction) &&
      (filter.status === 'all' || entry.status === filter.status) &&
      (filter.entryType === 'all' || entry.entryType === filter.entryType)
  );
  return [...rows].sort((a, b) => {
    if (filter.sort === 'amount') return b.amount - a.amount;
    if (filter.sort === 'remaining') return remainingOf(b) - remainingOf(a);
    if (filter.sort === 'updated') return b.updatedAt.localeCompare(a.updatedAt);
    return (a.dueDate ?? a.issueDate).localeCompare(b.dueDate ?? b.issueDate);
  });
}

export type FinanceStats = {
  receivable: number;
  payable: number;
  net: number;
  overdue: number;
  settled: number;
  open: number;
  loans: number;
};

export function financeStats(entries: FinanceEntry[]): FinanceStats {
  const receivable = entries
    .filter((entry) => entry.direction === 'receivable')
    .reduce((total, entry) => total + remainingOf(entry), 0);
  const payable = entries
    .filter((entry) => entry.direction === 'payable')
    .reduce((total, entry) => total + remainingOf(entry), 0);
  return {
    receivable,
    payable,
    net: receivable - payable,
    overdue: entries.filter((entry) => entry.status === 'overdue').length,
    settled: entries.filter((entry) => entry.status === 'settled').length,
    open: entries.filter((entry) => entry.status !== 'settled').length,
    loans: entries.filter((entry) => entry.entryType === 'loan').length
  };
}

/** Open obligations with a due date, soonest first - the widget's shortlist. */
export function upcomingDues(entries: FinanceEntry[], limit = 4): FinanceEntry[] {
  return entries
    .filter((entry) => entry.status !== 'settled' && entry.dueDate !== null)
    .sort((a, b) => (a.dueDate as string).localeCompare(b.dueDate as string))
    .slice(0, limit);
}

export type FinanceCalendarChip = {
  id: string;
  financeId: string;
  title: string;
  date: string;
  color: HexColor;
};

/** Due dates of open obligations as read-only calendar chips. */
export function financeCalendarChips(entries: FinanceEntry[]): FinanceCalendarChip[] {
  return entries
    .filter((entry) => entry.dueDate !== null && entry.status !== 'settled')
    .map((entry) => ({
      id: `finance:${entry.id}`,
      financeId: entry.id,
      title: entry.title.trim().length > 0 ? `${entry.partyName} · ${entry.title}` : entry.partyName,
      date: entry.dueDate as string,
      color: FINANCE_DIRECTION_COLORS[entry.direction]
    }));
}

export function validateFinanceEntryDraft(draft: FinanceEntryDraft): {
  partyName?: boolean;
  amount?: boolean;
  installments?: boolean;
} {
  const errors: { partyName?: boolean; amount?: boolean; installments?: boolean } = {};
  if (draft.partyName.trim().length === 0) errors.partyName = true;
  if (!Number.isFinite(draft.amount) || draft.amount <= 0) errors.amount = true;
  if (draft.entryType === 'loan') {
    const count = draft.installmentCount ?? 0;
    const per = draft.installmentAmount ?? 0;
    if (count < 1 || per <= 0 || per * count > draft.amount) errors.installments = true;
  }
  return errors;
}