// Meeting coordination, kept symmetrical with `src-tauri/src/meetings.rs`.
//
// A meeting is one record plus two child lists: who is coming (a phone-book
// contact, with attendance and lateness once it is over) and the agenda /
// follow-up items. An item that became a task keeps the task id, so the task,
// the meeting and the person all stay one chain.

import { formatIsoDisplay } from '../lib/calendar-system';
import { t } from '../i18n';
import type { HexColor } from '../lib/color';
import { DESIGN_COLORS } from '../lib/color';

export const MEETING_STATUSES = ['planned', 'held', 'held_late', 'cancelled'] as const;
export type MeetingStatus = (typeof MEETING_STATUSES)[number];

export const ATTENDANCE_STATES = ['unknown', 'present', 'late', 'absent', 'excused'] as const;
export type AttendanceState = (typeof ATTENDANCE_STATES)[number];

export const MEETING_ITEM_KINDS = ['agenda', 'followup'] as const;
export type MeetingItemKind = (typeof MEETING_ITEM_KINDS)[number];

export const ACTION_STATUSES = ['open', 'in_progress', 'done', 'cancelled'] as const;
export type ActionStatus = (typeof ACTION_STATUSES)[number];

/** What happened to a standing agenda item once the meeting was held. */
export const AGENDA_STATUSES = ['open', 'discussed', 'suspended', 'deferred', 'dropped', 'decided'] as const;
export type AgendaStatus = (typeof AGENDA_STATUSES)[number];
export type MeetingItemStatus = ActionStatus | AgendaStatus;

export const SERIES_CADENCES = ['weekly', 'biweekly', 'monthly'] as const;
export type SeriesCadence = (typeof SERIES_CADENCES)[number];

/** 0 = Sunday … 6 = Saturday, matching the backend and the office letter. */
export const WEEKDAYS = [0, 1, 2, 3, 4, 5, 6] as const;

export type MeetingAttendee = {
  contactId: string;
  required: boolean;
  attendance: AttendanceState;
  lateMinutes: number;
};

export type MeetingItem = {
  id: string;
  kind: MeetingItemKind;
  title: string;
  ownerContactId: string | null;
  dueDate: string | null;
  taskId: string | null;
  status: MeetingItemStatus;
  progress: number;
  closedAt: string | null;
  position: number;
  /** The earlier meeting this agenda item was deferred from, if any. */
  carriedFromMeetingId: string | null;
};

export type Meeting = {
  id: string;
  title: string;
  /** دستور کار — free text that goes out with the invitation. */
  agenda: string;
  /** صورت‌جلسه و یادداشت‌های بعد از جلسه. */
  minutes: string;
  location: string;
  /** Local wall clock, 'YYYY-MM-DDTHH:MM'. */
  startsAt: string;
  endsAt: string;
  status: MeetingStatus;
  projectId: string | null;
  seriesId: string | null;
  occurrenceDate: string | null;
  secretaryContactId: string | null;
  secretaryName: string;
  secretaryRole: string;
  secretaryPhone: string;
  /** Why the meeting was moved from its original slot. */
  rescheduleNote: string;
  attendees: MeetingAttendee[];
  items: MeetingItem[];
  createdAt: string;
  updatedAt: string;
};

export type MeetingItemDraft = {
  id: string | null;
  kind: MeetingItemKind;
  title: string;
  ownerContactId: string | null;
  dueDate: string | null;
  taskId: string | null;
  status: MeetingItemStatus;
  progress: number;
  closedAt: string | null;
  carriedFromMeetingId: string | null;
};

export type MeetingDraft = {
  title: string;
  agenda: string;
  minutes: string;
  location: string;
  startsAt: string;
  endsAt: string;
  status: MeetingStatus;
  projectId: string | null;
  secretaryContactId: string | null;
  secretaryName: string;
  secretaryRole: string;
  secretaryPhone: string;
  rescheduleNote: string;
  attendees: MeetingAttendee[];
  items: MeetingItemDraft[];
};

export type MeetingExportSummary = { path: string; bytes: number };

export type MeetingImportSummary = {
  readMeetings: number;
  readItems: number;
  updatedMeetings: number;
  createdMeetings: number;
  createdItems: number;
  updatedItems: number;
  skipped: number;
  warnings: string[];
};

export type MeetingSeriesAttendee = { contactId: string; required: boolean };

export type MeetingSeries = {
  id: string;
  title: string;
  unit: string;
  agenda: string;
  location: string;
  weekday: number;
  startTime: string;
  endTime: string;
  cadence: SeriesCadence;
  anchorDate: string;
  projectId: string | null;
  secretaryContactId: string | null;
  secretaryName: string;
  secretaryRole: string;
  secretaryPhone: string;
  attendees: MeetingSeriesAttendee[];
  active: boolean;
  /** 'YYYY-MM-DD' — generate occurrences up to this date; null = default horizon. */
  untilDate: string | null;
  /** Standing agenda items every new occurrence starts from. */
  agendaItems: string[];
  createdAt: string;
  updatedAt: string;
};

export type MeetingSeriesDraft = Omit<MeetingSeries, 'id' | 'createdAt' | 'updatedAt'>;

/** A follow-up joined to the meeting it came out of — the unit of the
 *  "مصوبات" view, because an action is meaningless without its meeting. */
export type MeetingAction = { meeting: Meeting; item: MeetingItem };

/** An unresolved follow-up from an earlier meeting, offered for the agenda. */
export type AgendaSuggestion = {
  sourceMeetingId: string;
  sourceMeetingTitle: string;
  sourceDate: string;
  title: string;
  ownerContactId: string | null;
  dueDate: string | null;
  status: ActionStatus;
  overdue: boolean;
};

/** One row of the meetings report. */
export type MeetingReportRow = {
  meetingId: string;
  title: string;
  startsAt: string;
  status: MeetingStatus;
  attendees: number;
  present: number;
  late: number;
  absent: number;
  actions: number;
  actionsOpen: number;
  actionsDone: number;
  actionsOverdue: number;
};

export const MEETING_TITLE_MAX_LENGTH = 200;
export const MEETING_ITEM_TITLE_MAX_LENGTH = 300;
export const MEETING_LOCATION_MAX_LENGTH = 200;
export const MAX_LATE_MINUTES = 1_440;

const statusKeys: Record<MeetingStatus, string> = {
  planned: 'meeting.status.planned',
  held: 'meeting.status.held',
  held_late: 'meeting.status.heldLate',
  cancelled: 'meeting.status.cancelled'
};

const attendanceKeys: Record<AttendanceState, string> = {
  unknown: 'meeting.attendance.unknown',
  present: 'meeting.attendance.present',
  late: 'meeting.attendance.late',
  absent: 'meeting.attendance.absent',
  excused: 'meeting.attendance.excused'
};

const actionKeys: Record<ActionStatus, string> = {
  open: 'meeting.action.open',
  in_progress: 'meeting.action.inProgress',
  done: 'meeting.action.done',
  cancelled: 'meeting.action.cancelled'
};

const agendaKeys: Record<AgendaStatus, string> = {
  open: 'meeting.agendaStatus.open',
  discussed: 'meeting.agendaStatus.discussed',
  suspended: 'meeting.agendaStatus.suspended',
  deferred: 'meeting.agendaStatus.deferred',
  dropped: 'meeting.agendaStatus.dropped',
  decided: 'meeting.agendaStatus.decided'
};

const cadenceKeys: Record<SeriesCadence, string> = {
  weekly: 'meeting.cadence.weekly',
  biweekly: 'meeting.cadence.biweekly',
  monthly: 'meeting.cadence.monthly'
};

const weekdayKeys = [
  'meeting.weekday.sun',
  'meeting.weekday.mon',
  'meeting.weekday.tue',
  'meeting.weekday.wed',
  'meeting.weekday.thu',
  'meeting.weekday.fri',
  'meeting.weekday.sat'
];

export function meetingStatusLabel(status: MeetingStatus): string {
  return t(statusKeys[status]);
}

export function attendanceLabel(state: AttendanceState): string {
  return t(attendanceKeys[state]);
}

export function actionStatusLabel(status: ActionStatus): string {
  return t(actionKeys[status] ?? 'meeting.action.open');
}

export function agendaStatusLabel(status: AgendaStatus): string {
  return t(agendaKeys[status] ?? 'meeting.agendaStatus.open');
}

export function cadenceLabel(cadence: SeriesCadence): string {
  return t(cadenceKeys[cadence] ?? 'meeting.cadence.weekly');
}

export function weekdayLabel(weekday: number): string {
  return t(weekdayKeys[weekday] ?? weekdayKeys[0]);
}

export function actionColor(status: ActionStatus): HexColor {
  if (status === 'done') return DESIGN_COLORS.success;
  if (status === 'cancelled') return '#9AA4B2';
  if (status === 'in_progress') return DESIGN_COLORS.info;
  return '#E9B949';
}

/** Calendar chip colour: planned is neutral, a held meeting is calm, a
 *  cancelled one is muted so it never competes with real work. */
export function meetingColor(status: MeetingStatus): HexColor {
  if (status === 'held') return DESIGN_COLORS.success;
  if (status === 'held_late') return '#E0A23C';
  if (status === 'cancelled') return '#9AA4B2';
  return DESIGN_COLORS.info;
}

/** 'YYYY-MM-DDTHH:MM' → a local Date, or null when the value is unusable. */
export function meetingDate(value: string): Date | null {
  const [datePart, timePart = '00:00'] = value.split('T');
  const [year, month, day] = datePart.split('-').map(Number);
  const [hour, minute] = timePart.split(':').map(Number);
  if (!year || !month || !day) return null;
  const date = new Date(year, month - 1, day, hour || 0, minute || 0);
  return Number.isNaN(date.getTime()) ? null : date;
}

export function isUpcoming(meeting: Meeting, now: Date): boolean {
  const start = meetingDate(meeting.startsAt);
  if (!start) return false;
  const end = meetingDate(meeting.endsAt) ?? start;
  return end.getTime() >= now.getTime();
}

/** Upcoming first (soonest on top), then the past, newest first. */
export function sortMeetings(meetings: Meeting[], now: Date): Meeting[] {
  return [...meetings].sort((left, right) => {
    const leftUpcoming = isUpcoming(left, now);
    const rightUpcoming = isUpcoming(right, now);
    if (leftUpcoming !== rightUpcoming) return leftUpcoming ? -1 : 1;
    return leftUpcoming
      ? left.startsAt.localeCompare(right.startsAt)
      : right.startsAt.localeCompare(left.startsAt);
  });
}

/** "۱۴۰۵/۰۸/۲۸ · ۱۰:۰۰–۱۱:۰۰" in the active display calendar. */
export function meetingWhen(meeting: Meeting, format: 'short' | 'long' = 'short'): string {
  const date = meeting.startsAt.slice(0, 10);
  const start = meeting.startsAt.slice(11, 16);
  const end = meeting.endsAt.slice(11, 16);
  const day = formatIsoDisplay(date, format);
  return `${day} · ${start}–${end}`;
}

export function meetingDay(meeting: Meeting, format: 'short' | 'long' = 'short'): string {
  return formatIsoDisplay(meeting.startsAt.slice(0, 10), format);
}

export function meetingTimeRange(meeting: Meeting): string {
  return `${meeting.startsAt.slice(11, 16)}–${meeting.endsAt.slice(11, 16)}`;
}

export function attendanceCounts(meeting: Meeting) {
  const counts = { present: 0, late: 0, absent: 0, excused: 0, unknown: 0 };
  for (const attendee of meeting.attendees) counts[attendee.attendance] += 1;
  return counts;
}

export function itemsOf(meeting: Meeting, kind: MeetingItemKind): MeetingItem[] {
  return meeting.items.filter((item) => item.kind === kind);
}

/** A draft for a new meeting, starting at the next full hour. */
export function emptyMeetingDraft(now: Date = new Date()): MeetingDraft {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate(), now.getHours() + 1, 0);
  const end = new Date(start.getTime() + 60 * 60 * 1000);
  return {
    title: '',
    agenda: '',
    minutes: '',
    location: '',
    startsAt: localStamp(start),
    endsAt: localStamp(end),
    status: 'planned',
    projectId: null,
    secretaryContactId: null,
    secretaryName: '',
    secretaryRole: '',
    secretaryPhone: '',
    rescheduleNote: '',
    attendees: [],
    items: []
  };
}

export function draftOf(meeting: Meeting): MeetingDraft {
  return {
    title: meeting.title,
    agenda: meeting.agenda,
    minutes: meeting.minutes,
    location: meeting.location,
    startsAt: meeting.startsAt,
    endsAt: meeting.endsAt,
    status: meeting.status,
    projectId: meeting.projectId,
    secretaryContactId: meeting.secretaryContactId,
    secretaryName: meeting.secretaryName,
    secretaryRole: meeting.secretaryRole,
    secretaryPhone: meeting.secretaryPhone,
    rescheduleNote: meeting.rescheduleNote,
    attendees: meeting.attendees.map((attendee) => ({ ...attendee })),
    items: meeting.items.map((item) => ({
      id: item.id,
      kind: item.kind,
      title: item.title,
      ownerContactId: item.ownerContactId,
      dueDate: item.dueDate,
      taskId: item.taskId,
      status: item.status,
      progress: item.progress,
      closedAt: item.closedAt,
      carriedFromMeetingId: item.carriedFromMeetingId
    }))
  };
}

/** 'YYYY-MM-DDTHH:MM' from a local Date. */
export function localStamp(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function validateMeetingDraft(draft: MeetingDraft): { field?: string; message: string } | null {
  if (!draft.title.trim()) return { field: 'title', message: t('meeting.errorTitle') };
  if (draft.title.trim().length > MEETING_TITLE_MAX_LENGTH) return { field: 'title', message: t('meeting.errorTitleLong') };
  if (!meetingDate(draft.startsAt)) return { field: 'startsAt', message: t('meeting.errorStart') };
  if (!meetingDate(draft.endsAt)) return { field: 'endsAt', message: t('meeting.errorEnd') };
  if (draft.endsAt < draft.startsAt) return { field: 'endsAt', message: t('meeting.errorOrder') };
  if (draft.items.some((item) => !item.title.trim())) return { field: 'items', message: t('meeting.errorItemTitle') };
  return null;
}

// --- Follow-ups as actions ------------------------------------------------

export function isActionOpen(item: MeetingItem): boolean {
  return item.kind === 'followup' && (item.status === 'open' || item.status === 'in_progress');
}

export function isActionOverdue(item: MeetingItem, now: Date = new Date()): boolean {
  if (!isActionOpen(item) || !item.dueDate) return false;
  const [year, month, day] = item.dueDate.split('-').map(Number);
  if (!year || !month || !day) return false;
  const due = new Date(year, month - 1, day, 23, 59, 59);
  return due.getTime() < now.getTime();
}

/** Every follow-up across every meeting, overdue first, then by due date. */
export function collectActions(meetings: Meeting[], now: Date = new Date()): MeetingAction[] {
  const rows: MeetingAction[] = [];
  for (const meeting of meetings) {
    for (const item of meeting.items) {
      if (item.kind === 'followup') rows.push({ meeting, item });
    }
  }
  return rows.sort((left, right) => {
    const leftOverdue = isActionOverdue(left.item, now);
    const rightOverdue = isActionOverdue(right.item, now);
    if (leftOverdue !== rightOverdue) return leftOverdue ? -1 : 1;
    const leftDone = left.item.status === 'done' || left.item.status === 'cancelled';
    const rightDone = right.item.status === 'done' || right.item.status === 'cancelled';
    if (leftDone !== rightDone) return leftDone ? 1 : -1;
    return (left.item.dueDate ?? '9999').localeCompare(right.item.dueDate ?? '9999');
  });
}

export function actionCounts(meetings: Meeting[], now: Date = new Date()) {
  const counts = { open: 0, inProgress: 0, done: 0, overdue: 0, total: 0 };
  for (const meeting of meetings) {
    for (const item of meeting.items) {
      if (item.kind !== 'followup') continue;
      counts.total += 1;
      if (item.status === 'open') counts.open += 1;
      if (item.status === 'in_progress') counts.inProgress += 1;
      if (item.status === 'done') counts.done += 1;
      if (isActionOverdue(item, now)) counts.overdue += 1;
    }
  }
  return counts;
}

/** The secretary's name, falling back to the role when only that is filled. */
export function secretaryLabel(meeting: Meeting): string {
  return meeting.secretaryName || meeting.secretaryRole || '';
}

// --- Recurring series ------------------------------------------------------

export function localDate(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

export function emptySeriesDraft(now: Date = new Date()): MeetingSeriesDraft {
  return {
    title: '',
    unit: '',
    agenda: '',
    location: '',
    weekday: now.getDay(),
    startTime: '09:00',
    endTime: '10:00',
    cadence: 'weekly',
    anchorDate: localDate(now),
    projectId: null,
    secretaryContactId: null,
    secretaryName: '',
    secretaryRole: '',
    secretaryPhone: '',
    attendees: [],
    active: true,
    untilDate: null,
    agendaItems: []
  };
}

export function seriesDraftOf(series: MeetingSeries): MeetingSeriesDraft {
  return {
    title: series.title,
    unit: series.unit,
    agenda: series.agenda,
    location: series.location,
    weekday: series.weekday,
    startTime: series.startTime,
    endTime: series.endTime,
    cadence: series.cadence,
    anchorDate: series.anchorDate,
    projectId: series.projectId,
    secretaryContactId: series.secretaryContactId,
    secretaryName: series.secretaryName,
    secretaryRole: series.secretaryRole,
    secretaryPhone: series.secretaryPhone,
    attendees: series.attendees.map((attendee) => ({ ...attendee })),
    active: series.active,
    untilDate: series.untilDate,
    agendaItems: [...series.agendaItems]
  };
}

export function validateSeriesDraft(draft: MeetingSeriesDraft): { field?: string; message: string } | null {
  if (!draft.title.trim()) return { field: 'title', message: t('meeting.errorTitle') };
  if (draft.weekday < 0 || draft.weekday > 6) return { field: 'weekday', message: t('meeting.errorWeekday') };
  if (!/^\d{2}:\d{2}$/.test(draft.startTime) || !/^\d{2}:\d{2}$/.test(draft.endTime)) {
    return { field: 'startTime', message: t('meeting.errorStart') };
  }
  if (draft.endTime <= draft.startTime) return { field: 'endTime', message: t('meeting.errorOrder') };
  if (draft.untilDate && !/^\d{4}-\d{2}-\d{2}$/.test(draft.untilDate)) {
    return { field: 'untilDate', message: t('meeting.errorUntilDate') };
  }
  return null;
}

/** "یکشنبه ۰۶:۳۰–۰۷:۳۰" for the weekly plan grid. */
export function seriesWhen(series: MeetingSeries): string {
  return `${weekdayLabel(series.weekday)} ${series.startTime}–${series.endTime}`;
}

export function reportTotals(rows: MeetingReportRow[]) {
  const totals = {
    meetings: rows.length,
    held: 0,
    attendees: 0,
    present: 0,
    actions: 0,
    open: 0,
    done: 0,
    overdue: 0
  };
  for (const row of rows) {
    if (row.status === 'held' || row.status === 'held_late') totals.held += 1;
    totals.attendees += row.attendees;
    totals.present += row.present + row.late;
    totals.actions += row.actions;
    totals.open += row.actionsOpen;
    totals.done += row.actionsDone;
    totals.overdue += row.actionsOverdue;
  }
  return totals;
}
