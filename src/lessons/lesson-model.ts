import { formatDisplayDate } from '../lib/calendar-system';
import type { HexColor } from '../lib/color';
import { t } from '../i18n';

export const LESSON_CATEGORIES = [
  'project',
  'mistake',
  'advice',
  'process',
  'technical',
  'financial',
  'other'
] as const;
export type LessonCategory = (typeof LESSON_CATEGORIES)[number];

export const LESSON_SOURCES = [
  'project',
  'mistake',
  'advice',
  'meeting',
  'reading',
  'training',
  'other'
] as const;
export type LessonSource = (typeof LESSON_SOURCES)[number];

export const LESSON_SEVERITIES = ['low', 'medium', 'high'] as const;
export type LessonSeverity = (typeof LESSON_SEVERITIES)[number];

export const LESSON_VISIBILITIES = ['private', 'team'] as const;
export type LessonVisibility = (typeof LESSON_VISIBILITIES)[number];

/** Where the lesson sits in its own life: still relevant, applied, or shelved. */
export const LESSON_STATUSES = ['open', 'applied', 'archived'] as const;
export type LessonStatus = (typeof LESSON_STATUSES)[number];

/** One concrete "do this next time" step. */
export type LessonAction = {
  id: string;
  text: string;
  done: boolean;
};

/** A user-defined category or source, with its own name and colour. */
export type LessonTaxonomy = {
  id: string;
  kind: 'category' | 'source';
  name: string;
  color: HexColor;
  position: number;
  createdAt: string;
  updatedAt: string;
};

export type LessonTaxonomyDraft = {
  kind: 'category' | 'source';
  name: string;
  color?: HexColor;
};

export type Lesson = {
  id: string;
  title: string;
  summary: string;
  body: string;
  /** A built-in slug or the id of a row in `lesson_taxonomy`. */
  category: string;
  sourceType: string;
  projectId: string | null;
  contactId: string | null;
  tags: string[];
  severity: LessonSeverity;
  visibility: LessonVisibility;
  status: LessonStatus;
  author: string;
  occurredAt: string | null;
  reviewAt: string | null;
  sourceRef: string;
  isPinned: boolean;
  recurrenceCount: number;
  lastOccurredAt: string | null;
  actions: LessonAction[];
  createdAt: string;
  updatedAt: string;
};

export type LessonDraft = Omit<Lesson, 'id' | 'createdAt' | 'updatedAt' | 'recurrenceCount' | 'lastOccurredAt'>;

export const LESSON_CATEGORY_COLORS: Record<LessonCategory, HexColor> = {
  project: '#4FC9DA',
  mistake: '#E86A6A',
  advice: '#E7A3B8',
  process: '#8B7BD8',
  technical: '#5B8DEF',
  financial: '#E0A458',
  other: '#94A3B8'
};

export const LESSON_SEVERITY_COLORS: Record<LessonSeverity, HexColor> = {
  low: '#8FBF6A',
  medium: '#E0A458',
  high: '#E86A6A'
};

export const LESSON_STATUS_COLORS: Record<LessonStatus, HexColor> = {
  open: '#5B8DEF',
  applied: '#3FAE7A',
  archived: '#94A3B8'
};

export function emptyLessonAction(text = ''): LessonAction {
  const generator = globalThis.crypto;
  const id =
    generator && typeof generator.randomUUID === 'function'
      ? generator.randomUUID()
      : `action-${Date.now()}-${Math.random().toString(16).slice(2)}`;
  return { id, text, done: false };
}

export function emptyLessonDraft(): LessonDraft {
  return {
    title: '',
    summary: '',
    body: '',
    category: 'project',
    sourceType: 'project',
    projectId: null,
    contactId: null,
    tags: [],
    severity: 'medium',
    visibility: 'private',
    status: 'open',
    author: '',
    occurredAt: null,
    reviewAt: null,
    sourceRef: '',
    isPinned: false,
    actions: []
  };
}

export function lessonToDraft(lesson: Lesson): LessonDraft {
  return {
    title: lesson.title,
    summary: lesson.summary,
    body: lesson.body,
    category: lesson.category,
    sourceType: lesson.sourceType,
    projectId: lesson.projectId,
    contactId: lesson.contactId,
    tags: [...lesson.tags],
    severity: lesson.severity,
    visibility: lesson.visibility,
    status: lesson.status,
    author: lesson.author,
    occurredAt: lesson.occurredAt,
    reviewAt: lesson.reviewAt,
    sourceRef: lesson.sourceRef,
    isPinned: lesson.isPinned,
    actions: lesson.actions.map((action) => ({ ...action }))
  };
}

export function lessonCategoryKey(category: LessonCategory) {
  return `lessons.category.${category}`;
}

export function lessonSourceKey(source: LessonSource) {
  return `lessons.source.${source}`;
}

export function lessonSeverityKey(severity: LessonSeverity) {
  return `lessons.severity.${severity}`;
}

export function lessonVisibilityKey(visibility: LessonVisibility) {
  return `lessons.visibility.${visibility}`;
}

export function lessonStatusKey(status: LessonStatus) {
  return `lessons.status.${status}`;
}

function customTaxonomy(value: string, rows: LessonTaxonomy[], kind: 'category' | 'source') {
  return rows.find((row) => row.kind === kind && row.id === value) ?? null;
}

/** Built-in categories translate; custom ones carry their own name. */
export function lessonCategoryLabel(value: string, taxonomy: LessonTaxonomy[] = []): string {
  const custom = customTaxonomy(value, taxonomy, 'category');
  if (custom) return custom.name;
  if ((LESSON_CATEGORIES as readonly string[]).includes(value)) {
    return t(lessonCategoryKey(value as LessonCategory));
  }
  return t('lessons.category.other');
}

export function lessonSourceLabel(value: string, taxonomy: LessonTaxonomy[] = []): string {
  const custom = customTaxonomy(value, taxonomy, 'source');
  if (custom) return custom.name;
  if ((LESSON_SOURCES as readonly string[]).includes(value)) {
    return t(lessonSourceKey(value as LessonSource));
  }
  return t('lessons.source.other');
}

export function lessonCategoryColor(value: string, taxonomy: LessonTaxonomy[] = []): HexColor {
  const custom = customTaxonomy(value, taxonomy, 'category');
  if (custom) return custom.color;
  return LESSON_CATEGORY_COLORS[value as LessonCategory] ?? LESSON_CATEGORY_COLORS.other;
}

export function displayLessonDate(iso: string | null): string {
  if (!iso) return '';
  const [year, month, day] = iso.slice(0, 10).split('-').map(Number);
  if (!year || !month || !day) return iso;
  return formatDisplayDate(new Date(year, month - 1, day), 'short');
}

export function todayIsoDate(): string {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** The date a review lands on, counted from today. */
export function nextReviewIso(days: number, from = new Date()): string {
  const next = new Date(from.getFullYear(), from.getMonth(), from.getDate() + days);
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${next.getFullYear()}-${pad(next.getMonth() + 1)}-${pad(next.getDate())}`;
}

export function isReviewDue(lesson: Lesson, today: string): boolean {
  return lesson.reviewAt !== null && lesson.reviewAt <= today && lesson.status !== 'archived';
}

export function actionProgress(lesson: Pick<Lesson, 'actions'>): { done: number; total: number } {
  return {
    done: lesson.actions.filter((action) => action.done).length,
    total: lesson.actions.length
  };
}

function searchable(lesson: Lesson) {
  return [
    lesson.title,
    lesson.summary,
    lesson.body,
    lesson.author,
    lesson.sourceRef,
    ...lesson.tags,
    ...lesson.actions.map((action) => action.text)
  ]
    .join(' ')
    .toLocaleLowerCase();
}

export function matchesLesson(lesson: Lesson, query: string) {
  const needle = query.trim().toLocaleLowerCase();
  return needle.length === 0 || searchable(lesson).includes(needle);
}

export type LessonView = 'all' | 'pinned' | 'review' | 'repeated' | 'applied';

export type LessonFilter = {
  query: string;
  view: LessonView;
  category: string;
  severity: LessonSeverity | 'all';
  visibility: LessonVisibility | 'all';
  sort: 'updated' | 'occurred' | 'title' | 'recurrence';
};

export function filterLessons(lessons: Lesson[], filter: LessonFilter, today = todayIsoDate()): Lesson[] {
  const rows = lessons.filter((lesson) => {
    if (!matchesLesson(lesson, filter.query)) return false;
    if (filter.category !== 'all' && lesson.category !== filter.category) return false;
    if (filter.severity !== 'all' && lesson.severity !== filter.severity) return false;
    if (filter.visibility !== 'all' && lesson.visibility !== filter.visibility) return false;
    if (filter.view === 'pinned' && !lesson.isPinned) return false;
    if (filter.view === 'review' && !isReviewDue(lesson, today)) return false;
    if (filter.view === 'repeated' && lesson.recurrenceCount < 1) return false;
    if (filter.view === 'applied' && lesson.status !== 'applied') return false;
    return true;
  });
  return [...rows].sort((a, b) => {
    if (a.isPinned !== b.isPinned) return a.isPinned ? -1 : 1;
    if (filter.sort === 'title') return a.title.localeCompare(b.title);
    if (filter.sort === 'recurrence') return b.recurrenceCount - a.recurrenceCount;
    if (filter.sort === 'occurred') {
      return (b.occurredAt ?? '').localeCompare(a.occurredAt ?? '');
    }
    return b.updatedAt.localeCompare(a.updatedAt);
  });
}

export type LessonStats = {
  total: number;
  pinned: number;
  high: number;
  reviewDue: number;
  repeated: number;
  applied: number;
  openActions: number;
};

export function lessonStats(lessons: Lesson[], todayIso: string): LessonStats {
  return {
    total: lessons.length,
    pinned: lessons.filter((lesson) => lesson.isPinned).length,
    high: lessons.filter((lesson) => lesson.severity === 'high').length,
    reviewDue: lessons.filter((lesson) => isReviewDue(lesson, todayIso)).length,
    repeated: lessons.filter((lesson) => lesson.recurrenceCount > 0).length,
    applied: lessons.filter((lesson) => lesson.status === 'applied').length,
    openActions: lessons.reduce(
      (total, lesson) => total + lesson.actions.filter((action) => !action.done).length,
      0
    )
  };
}

export type LessonCalendarChip = {
  id: string;
  lessonId: string;
  title: string;
  date: string;
  color: HexColor;
};

/** Review dates as read-only calendar chips, one per live lesson. */
export function lessonCalendarChips(lessons: Lesson[]): LessonCalendarChip[] {
  return lessons
    .filter((lesson) => lesson.reviewAt !== null && lesson.status !== 'archived')
    .map((lesson) => ({
      id: `lesson:${lesson.id}`,
      lessonId: lesson.id,
      title: lesson.title,
      date: lesson.reviewAt as string,
      color: lessonCategoryColor(lesson.category)
    }));
}

export function validateLessonDraft(draft: LessonDraft): { title?: boolean } {
  return draft.title.trim().length === 0 ? { title: true } : {};
}
