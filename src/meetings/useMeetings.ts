import { useCallback, useEffect, useRef, useState } from 'react';
import { useNowlyRepository } from '../data/RepositoryContext';
import { t } from '../i18n';
import type {
  AgendaSuggestion,
  Meeting,
  MeetingDraft,
  MeetingExportSummary,
  MeetingImportSummary,
  MeetingReportRow,
  MeetingSeries,
  MeetingSeriesDraft
} from './meeting-model';

/** Fired after a meeting is written so every list (widget, calendar) re-reads. */
export const MEETINGS_CHANGED_EVENT = 'resa:meetings-changed';

export type MeetingsResource = {
  status: 'loading' | 'ready' | 'error';
  data: Meeting[];
  message?: string;
};

export type MeetingSeriesResource = {
  status: 'loading' | 'ready' | 'error';
  data: MeetingSeries[];
  message?: string;
};

function messageFrom(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('meeting.readError');
}

function missing(command: string) {
  return new Error(t('meeting.unavailable', { command }));
}

export function useMeetings() {
  const repository = useNowlyRepository();
  const [meetings, setMeetings] = useState<MeetingsResource>({ status: 'loading', data: [] });
  const [series, setSeries] = useState<MeetingSeriesResource>({ status: 'loading', data: [] });
  const [report, setReport] = useState<MeetingReportRow[]>([]);
  const requestIdRef = useRef(0);
  const seriesRequestIdRef = useRef(0);

  const read = useCallback(async (silent: boolean) => {
    const requestId = ++requestIdRef.current;
    if (!silent) setMeetings((current) => ({ status: 'loading', data: current.data }));
    try {
      const write = repository.listMeetings;
      if (!write) throw missing('listMeetings');
      const data = await write.call(repository);
      if (requestId === requestIdRef.current) {
        setMeetings({ status: 'ready', data: data.map((meeting) => ({ ...meeting })) });
      }
    } catch (error) {
      if (!silent && requestId === requestIdRef.current) {
        setMeetings((current) => ({ status: 'error', data: current.data, message: messageFrom(error) }));
      }
    }
  }, [repository]);

  const readSeries = useCallback(async (silent: boolean) => {
    const requestId = ++seriesRequestIdRef.current;
    if (!silent) setSeries((current) => ({ status: 'loading', data: current.data }));
    try {
      const write = repository.listMeetingSeries;
      if (!write) throw missing('listMeetingSeries');
      const data = await write.call(repository);
      if (requestId === seriesRequestIdRef.current) {
        setSeries({ status: 'ready', data: data.map((row) => ({ ...row })) });
      }
    } catch (error) {
      if (!silent && requestId === seriesRequestIdRef.current) {
        setSeries((current) => ({ status: 'error', data: current.data, message: messageFrom(error) }));
      }
    }
  }, [repository]);

  const readReport = useCallback(async () => {
    const write = repository.meetingReport;
    if (!write) return;
    try {
      setReport(await write.call(repository));
    } catch {
      /* the report is read-only; a failure leaves the previous rows in place */
    }
  }, [repository]);

  const reload = useCallback(() => Promise.all([read(false), readSeries(false), readReport()]), [read, readSeries, readReport]);
  const refresh = useCallback(() => Promise.all([read(true), readSeries(true), readReport()]), [read, readSeries, readReport]);

  useEffect(() => { void reload(); }, [reload]);

  // The widget and the calendar each hold their own list; a save in one place
  // has to reach the other without a full page reload.
  useEffect(() => {
    const handler = () => { void refresh(); };
    window.addEventListener(MEETINGS_CHANGED_EVENT, handler);
    return () => window.removeEventListener(MEETINGS_CHANGED_EVENT, handler);
  }, [refresh]);

  const saveMeeting = useCallback(async (id: string | null, draft: MeetingDraft): Promise<Meeting> => {
    const write = repository.saveMeeting;
    if (!write) throw missing('saveMeeting');
    const saved = await write.call(repository, id, draft);
    await reload();
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
    return saved;
  }, [reload, repository]);

  const deleteMeeting = useCallback(async (id: string) => {
    const write = repository.deleteMeeting;
    if (!write) throw missing('deleteMeeting');
    await write.call(repository, id);
    // Refresh in the background: the row is already gone, so the dialog can
    // close at once instead of waiting for the whole list to reload.
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
  }, [repository]);

  const deleteMeetings = useCallback(async (ids: string[]): Promise<number> => {
    if (ids.length === 0) return 0;
    const write = repository.deleteMeetings;
    if (!write) {
      // Older builds only know the single-row command; keep the batch working.
      const single = repository.deleteMeeting;
      if (!single) throw missing('deleteMeetings');
      for (const id of ids) await single.call(repository, id);
      window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
      return ids.length;
    }
    const removed = await write.call(repository, ids);
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
    return removed;
  }, [reload, repository]);

  const exportMeeting = useCallback(async (id: string, path: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeeting;
    if (!write) throw missing('exportMeeting');
    return write.call(repository, id, path);
  }, [repository]);

  const exportTemplate = useCallback(async (ids: string[], path: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeetingTemplate;
    if (!write) throw missing('exportMeetingTemplate');
    return write.call(repository, path, ids);
  }, [repository]);

  const exportMinutesForm = useCallback(async (ids: string[], path: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeetingMinutesForm;
    if (!write) throw missing('exportMeetingMinutesForm');
    return write.call(repository, path, ids);
  }, [repository]);

  const exportMinutesBlank = useCallback(async (path: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeetingMinutesBlank;
    if (!write) throw missing('exportMeetingMinutesBlank');
    return write.call(repository, path);
  }, [repository]);

  const importMinutes = useCallback(async (path: string, commit: boolean): Promise<MeetingImportSummary> => {
    const write = repository.importMeetingMinutes;
    if (!write) throw missing('importMeetingMinutes');
    const summary = await write.call(repository, path, commit);
    if (commit) {
      await reload();
      window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
    }
    return summary;
  }, [reload, repository]);

  const saveSeries = useCallback(async (id: string | null, draft: MeetingSeriesDraft): Promise<MeetingSeries> => {
    const write = repository.saveMeetingSeries;
    if (!write) throw missing('saveMeetingSeries');
    const saved = await write.call(repository, id, draft);
    await reload();
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
    return saved;
  }, [reload, repository]);

  const deleteSeries = useCallback(async (id: string) => {
    const write = repository.deleteMeetingSeries;
    if (!write) throw missing('deleteMeetingSeries');
    await write.call(repository, id);
    // Refresh in the background: the row is already gone, so the dialog can
    // close at once instead of waiting for the whole list to reload.
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
  }, [repository]);

  const generateOccurrences = useCallback(async (seriesId: string | null, weeksAhead: number | null = 8) => {
    const write = repository.generateMeetingOccurrences;
    if (!write) throw missing('generateMeetingOccurrences');
    const created = await write.call(repository, seriesId, weeksAhead);
    await reload();
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
    return created;
  }, [reload, repository]);

  const seedPlan = useCallback(async () => {
    const write = repository.seedMeetingPlan;
    if (!write) throw missing('seedMeetingPlan');
    const rows = await write.call(repository);
    await reload();
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
    return rows;
  }, [reload, repository]);

  const exportActions = useCallback(async (path: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeetingActions;
    if (!write) throw missing('exportMeetingActions');
    return write.call(repository, path);
  }, [repository]);

  const exportSchedule = useCallback(async (path: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeetingSchedule;
    if (!write) throw missing('exportMeetingSchedule');
    return write.call(repository, path);
  }, [repository]);

  const suggestAgenda = useCallback(async (seriesId: string | null, meetingId: string | null): Promise<AgendaSuggestion[]> => {
    const write = repository.meetingAgendaSuggestions;
    if (!write) return [];
    return write.call(repository, seriesId, meetingId);
  }, [repository]);

  const exportReport = useCallback(async (path: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeetingReport;
    if (!write) throw missing('exportMeetingReport');
    return write.call(repository, path);
  }, [repository]);

  const exportReportHtml = useCallback(async (path: string, from: string, to: string): Promise<MeetingExportSummary> => {
    const write = repository.exportMeetingReportHtml;
    if (!write) throw missing('exportMeetingReportHtml');
    return write.call(repository, path, from, to);
  }, [repository]);

  const promoteToNextAgenda = useCallback(async (itemId: string): Promise<string> => {
    const write = repository.promoteMeetingItemToNextAgenda;
    if (!write) throw missing('promoteMeetingItemToNextAgenda');
    const nextId = await write.call(repository, itemId);
    window.dispatchEvent(new Event(MEETINGS_CHANGED_EVENT));
    return nextId;
  }, [repository]);

  return {
    meetings,
    series,
    report,
    reload,
    refresh,
    saveMeeting,
    deleteMeeting,
    deleteMeetings,
    exportMeeting,
    exportTemplate,
    exportMinutesForm,
    exportMinutesBlank,
    importMinutes,
    saveSeries,
    deleteSeries,
    generateOccurrences,
    seedPlan,
    exportActions,
    exportSchedule,
    suggestAgenda,
    exportReport,
    exportReportHtml,
    promoteToNextAgenda,
    canExport: Boolean(repository.exportMeeting),
    canTransfer: Boolean(
      (repository.exportMeetingMinutesForm || repository.exportMeetingTemplate) && repository.importMeetingMinutes
    ),
    canBlankForm: Boolean(repository.exportMeetingMinutesBlank),
    canReportHtml: Boolean(repository.exportMeetingReportHtml),
    canManageSeries: Boolean(repository.saveMeetingSeries)
  };
}
