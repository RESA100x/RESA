import { describe, expect, it } from 'vitest';
import {
  addMonthsIso,
  daysUntil,
  emptyFinanceEntryDraft,
  financeCalendarChips,
  financeStats,
  filterFinance,
  installmentProgress,
  installmentSchedule,
  paidPercent,
  remainingOf,
  upcomingDues,
  validateFinanceEntryDraft,
  type FinanceEntry
} from './finance-model';

function entry(overrides: Partial<FinanceEntry> = {}): FinanceEntry {
  return {
    id: 'f1',
    direction: 'receivable',
    entryType: 'simple',
    partyName: 'Sara',
    contactId: null,
    title: 'Laptop',
    amount: 10_000_000,
    currency: 'IRT',
    issueDate: '2026-11-01',
    dueDate: '2026-12-01',
    installmentCount: null,
    installmentAmount: null,
    notes: '',
    tags: [],
    paidTotal: 4_000_000,
    paymentCount: 1,
    status: 'partial',
    createdAt: '2026-11-01T10:00:00Z',
    updatedAt: '2026-11-02T10:00:00Z',
    payments: [],
    ...overrides
  };
}

function loan(overrides: Partial<FinanceEntry> = {}): FinanceEntry {
  return entry({
    id: 'loan',
    entryType: 'loan',
    amount: 12_000_000,
    paidTotal: 0,
    dueDate: '2026-11-15',
    installmentCount: 12,
    installmentAmount: 1_000_000,
    ...overrides
  });
}

describe('finance model', () => {
  it('computes the remaining balance and paid share', () => {
    expect(remainingOf(entry())).toBe(6_000_000);
    expect(paidPercent(entry())).toBe(40);
    expect(remainingOf(entry({ paidTotal: 12_000_000 }))).toBe(0);
    expect(paidPercent(entry({ paidTotal: 12_000_000 }))).toBe(100);
  });

  it('filters by text, direction, status and entry type', () => {
    const rows = [
      entry(),
      entry({ id: 'f2', direction: 'payable', partyName: 'Ali', status: 'overdue' }),
      entry({ id: 'f3', partyName: 'Nima', status: 'settled', paidTotal: 10_000_000 }),
      loan()
    ];
    const base = {
      query: '',
      direction: 'all' as const,
      status: 'all' as const,
      entryType: 'all' as const,
      sort: 'due' as const
    };
    expect(filterFinance(rows, { ...base, query: 'ali' })[0].id).toBe('f2');
    expect(filterFinance(rows, { ...base, direction: 'receivable' })).toHaveLength(3);
    expect(filterFinance(rows, { ...base, status: 'settled' })[0].id).toBe('f3');
    expect(filterFinance(rows, { ...base, entryType: 'loan' })[0].id).toBe('loan');
  });

  it('sums open balances and counts overdue entries', () => {
    const stats = financeStats([
      entry(),
      entry({ id: 'f2', direction: 'payable', paidTotal: 0, status: 'overdue' }),
      entry({ id: 'f3', paidTotal: 10_000_000, status: 'settled' }),
      loan()
    ]);
    expect(stats.receivable).toBe(18_000_000);
    expect(stats.payable).toBe(10_000_000);
    expect(stats.net).toBe(8_000_000);
    expect(stats.overdue).toBe(1);
    expect(stats.settled).toBe(1);
    expect(stats.open).toBe(3);
    expect(stats.loans).toBe(1);
  });

  it('shows due dates of open obligations on the calendar only', () => {
    const chips = financeCalendarChips([
      entry(),
      entry({ id: 'f2', status: 'settled', paidTotal: 10_000_000 }),
      entry({ id: 'f3', dueDate: null })
    ]);
    expect(chips).toHaveLength(1);
    expect(chips[0]).toMatchObject({ financeId: 'f1', date: '2026-12-01' });
  });

  it('requires a party and a positive amount', () => {
    expect(validateFinanceEntryDraft(emptyFinanceEntryDraft())).toEqual({
      partyName: true,
      amount: true
    });
    expect(
      validateFinanceEntryDraft({ ...emptyFinanceEntryDraft(), partyName: 'Ali', amount: 1 })
    ).toEqual({});
  });

  it('rejects a loan whose instalments exceed the total', () => {
    const draft = {
      ...emptyFinanceEntryDraft(),
      partyName: 'Bank',
      amount: 10_000_000,
      entryType: 'loan' as const,
      installmentCount: 12,
      installmentAmount: 1_000_000
    };
    expect(validateFinanceEntryDraft(draft)).toEqual({ installments: true });
    expect(validateFinanceEntryDraft({ ...draft, amount: 12_000_000 })).toEqual({});
  });

  it('derives the instalment schedule from the paid total', () => {
    const rows = installmentSchedule(loan({ paidTotal: 2_500_000 }));
    expect(rows).toHaveLength(12);
    expect(rows[0].status).toBe('paid');
    expect(rows[1].status).toBe('paid');
    expect(rows[2].status).toBe('next');
    expect(rows[3].status).toBe('pending');
    expect(rows[0].dueDate < rows[1].dueDate).toBe(true);
    expect(installmentProgress(loan({ paidTotal: 2_500_000 }))).toEqual({ paid: 2, count: 12 });
    expect(installmentProgress(entry())).toBeNull();
  });

  it('marks an unpaid instalment past its date as overdue', () => {
    const rows = installmentSchedule(loan({ paidTotal: 0, dueDate: '2020-01-15' }));
    expect(rows.every((row) => row.status === 'overdue' || row.status === 'next')).toBe(true);
    expect(rows[0].status).toBe('overdue');
  });

  it('keeps the day of the month when adding months', () => {
    expect(addMonthsIso('2026-03-15', 0)).toBe('2026-03-15');
    const next = addMonthsIso('2026-03-15', 1);
    expect(next > '2026-03-15').toBe(true);
    expect(next < '2026-05-01').toBe(true);
    expect(daysUntil(next)).not.toBeNull();
    expect(daysUntil('2000-01-01')).toBeLessThan(0);
  });

  it('shortlists the soonest open due dates', () => {
    const rows = upcomingDues([
      entry({ id: 'late', dueDate: '2026-01-01' }),
      entry({ id: 'soon', dueDate: '2026-02-01' }),
      entry({ id: 'settled', dueDate: '2025-01-01', status: 'settled', paidTotal: 10_000_000 }),
      entry({ id: 'none', dueDate: null })
    ]);
    expect(rows.map((row) => row.id)).toEqual(['late', 'soon']);
  });
});
