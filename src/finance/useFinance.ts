import { useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useNowlyRepository } from '../data/RepositoryContext';
import { t } from '../i18n';
import type {
  FinanceEntry,
  FinanceEntryDraft,
  FinancePayment,
  FinancePaymentDraft
} from './finance-model';

export type FinanceResource = {
  status: 'loading' | 'ready' | 'error';
  data: FinanceEntry[];
  message?: string;
};

function messageFrom(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('finance.readError');
}

function missing(command: string) {
  return new Error(t('finance.unavailable', { command }));
}

export function useFinance() {
  const repository = useNowlyRepository();
  const [entries, setEntries] = useState<FinanceResource>({ status: 'loading', data: [] });
  const requestIdRef = useRef(0);

  const load = useCallback(
    async (silent: boolean) => {
      const requestId = ++requestIdRef.current;
      if (!silent) setEntries((current) => ({ status: 'loading', data: current.data }));
      try {
        const read = repository.listFinanceEntries;
        if (!read) throw missing('listFinanceEntries');
        const rows = await read.call(repository);
        if (requestId === requestIdRef.current) {
          setEntries({ status: 'ready', data: rows.map((entry) => ({ ...entry })) });
        }
      } catch (error) {
        if (!silent && requestId === requestIdRef.current) {
          setEntries((current) => ({ status: 'error', data: current.data, message: messageFrom(error) }));
        }
      }
    },
    [repository]
  );

  useEffect(() => {
    void load(false);
  }, [load]);

  // The calendar shows due payments from its own copy of the ledger.
  useEffect(() => {
    let stop: (() => void) | null = null;
    let cancelled = false;
    void listen('finance-changed', () => void load(true))
      .then((remove) => {
        if (cancelled) remove();
        else stop = remove;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [load]);

  const createEntry = useCallback(
    async (draft: FinanceEntryDraft) => {
      const write = repository.createFinanceEntry;
      if (!write) throw missing('createFinanceEntry');
      const created = await write.call(repository, draft);
      await load(true);
      return created;
    },
    [load, repository]
  );

  const updateEntry = useCallback(
    async (entry: FinanceEntry, draft: FinanceEntryDraft) => {
      const write = repository.updateFinanceEntry;
      if (!write) throw missing('updateFinanceEntry');
      const updated = await write.call(repository, entry.id, draft);
      await load(true);
      return updated;
    },
    [load, repository]
  );

  const deleteEntry = useCallback(
    async (entry: FinanceEntry) => {
      const write = repository.deleteFinanceEntry;
      if (!write) throw missing('deleteFinanceEntry');
      await write.call(repository, entry.id);
      await load(true);
    },
    [load, repository]
  );

  const addPayment = useCallback(
    async (entry: FinanceEntry, draft: FinancePaymentDraft) => {
      const write = repository.addFinancePayment;
      if (!write) throw missing('addFinancePayment');
      const updated = await write.call(repository, entry.id, draft);
      await load(true);
      return updated;
    },
    [load, repository]
  );

  const updatePayment = useCallback(
    async (payment: FinancePayment, draft: FinancePaymentDraft) => {
      const write = repository.updateFinancePayment;
      if (!write) throw missing('updateFinancePayment');
      const updated = await write.call(repository, payment.id, draft);
      await load(true);
      return updated;
    },
    [load, repository]
  );

  const deletePayment = useCallback(
    async (payment: FinancePayment) => {
      const write = repository.deleteFinancePayment;
      if (!write) throw missing('deleteFinancePayment');
      const updated = await write.call(repository, payment.id);
      await load(true);
      return updated;
    },
    [load, repository]
  );

  return {
    entries,
    reload: () => load(false),
    createEntry,
    updateEntry,
    deleteEntry,
    addPayment,
    updatePayment,
    deletePayment
  };
}
