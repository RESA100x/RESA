// Shared types for the workspace-wide features: files attached to a task, a
// project or a meeting; the two-way links that join records to each other; the
// timesheet; and the "today" dashboard snapshot.
//
// Every shape mirrors the camelCase JSON the Rust commands return, so the
// repository can pass the reply straight through without a translation layer.

/** Record types that can own an attachment. */
export type AttachmentEntityKind = 'task' | 'project' | 'meeting' | 'meeting_item';

/** Record types a link may join. Contacts are a link target but never a source. */
export type LinkEntityKind = AttachmentEntityKind | 'contact';

/** The other side of a link, resolved to a title at read time. */
export type EntityLink = {
  entityType: LinkEntityKind;
  entityId: string;
  title: string;
  subtitle: string;
};

/** One stretch of recorded work. `endedAt` is null while the timer runs. */
export type TimeEntry = {
  id: string;
  taskId: string | null;
  projectId: string | null;
  startedAt: string;
  endedAt: string | null;
  note: string;
  createdAt: string;
};

/** A time entry with the task/project names and its measured length. */
export type TimeEntryView = TimeEntry & {
  taskTitle: string | null;
  projectName: string | null;
  /** Whole seconds; measured against now while the entry is running. */
  seconds: number;
  running: boolean;
};

export type ProjectTime = {
  projectId: string | null;
  projectName: string;
  seconds: number;
};

export type DayTime = { date: string; seconds: number };

export type TimeSummary = {
  totalSeconds: number;
  entryCount: number;
  byProject: ProjectTime[];
  byDay: DayTime[];
  running: TimeEntryView | null;
};

export type DashboardEvent = {
  id: string;
  title: string;
  startAt: string;
  endAt: string;
  allDay: boolean;
  color: string;
};

export type DashboardTasks = {
  open: number;
  overdue: number;
  dueToday: number;
  completedToday: number;
};

export type DashboardDay = { date: string; due: number; completed: number };

export type DashboardSnapshot = {
  /** Local calendar date, `YYYY-MM-DD`. */
  today: string;
  generatedAt: string;
  events: DashboardEvent[];
  tasks: DashboardTasks;
  /** Last seven days, oldest first, ending today. */
  week: DashboardDay[];
  /** Last fourteen days of completions, oldest first. */
  trend: DashboardDay[];
  projects: { active: number; late: number };
  finance: { receivable: number; payable: number };
  time: {
    todaySeconds: number;
    weekSeconds: number;
    runningTask: string | null;
    runningProject: string | null;
    runningStartedAt: string | null;
  };
};
