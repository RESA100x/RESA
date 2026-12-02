import { describe, expect, it } from 'vitest';
import {
  actionProgress,
  emptyLessonAction,
  emptyLessonDraft,
  filterLessons,
  isReviewDue,
  lessonCategoryColor,
  lessonCategoryLabel,
  lessonCalendarChips,
  lessonSourceLabel,
  lessonStats,
  nextReviewIso,
  validateLessonDraft,
  type Lesson,
  type LessonFilter,
  type LessonTaxonomy
} from './lesson-model';

function lesson(overrides: Partial<Lesson> = {}): Lesson {
  return {
    id: 'l1',
    title: 'Price before scope',
    summary: 'Agree on the price before writing code.',
    body: '',
    category: 'mistake',
    sourceType: 'project',
    projectId: null,
    contactId: null,
    tags: ['pricing'],
    severity: 'high',
    visibility: 'private',
    status: 'open',
    author: 'Reza',
    occurredAt: '2026-11-01',
    reviewAt: null,
    sourceRef: '',
    isPinned: false,
    recurrenceCount: 0,
    lastOccurredAt: null,
    actions: [],
    createdAt: '2026-11-01T10:00:00Z',
    updatedAt: '2026-11-02T10:00:00Z',
    ...overrides
  };
}

function filter(overrides: Partial<LessonFilter> = {}): LessonFilter {
  return {
    query: '',
    view: 'all',
    category: 'all',
    severity: 'all',
    visibility: 'all',
    sort: 'updated',
    ...overrides
  };
}

describe('lesson model', () => {
  it('filters by text, category, severity and view', () => {
    const rows = [
      lesson(),
      lesson({ id: 'l2', title: 'Hire slowly', category: 'advice', severity: 'low', isPinned: true, tags: [] }),
      lesson({ id: 'l3', title: 'Backups', category: 'technical', tags: ['ops'] })
    ];
    expect(filterLessons(rows, filter({ query: 'pricing' }))).toHaveLength(1);
    expect(filterLessons(rows, filter({ category: 'technical' }))[0].id).toBe('l3');
    expect(filterLessons(rows, filter({ severity: 'high' }))).toHaveLength(2);
    expect(filterLessons(rows, filter({ view: 'pinned' }))[0].id).toBe('l2');
  });

  it('searches inside the next-time actions too', () => {
    const rows = [
      lesson({ actions: [emptyLessonAction('send the invoice first')] }),
      lesson({ id: 'l2', title: 'Other' })
    ];
    expect(filterLessons(rows, filter({ query: 'invoice' }))).toHaveLength(1);
  });

  it('splits views for review, repeated and applied lessons', () => {
    const rows = [
      lesson({ id: 'due', reviewAt: '2026-11-20' }),
      lesson({ id: 'future', reviewAt: '2027-01-01' }),
      lesson({ id: 'rep', recurrenceCount: 3 }),
      lesson({ id: 'done', status: 'applied' }),
      lesson({ id: 'gone', status: 'archived', reviewAt: '2026-11-01' })
    ];
    expect(filterLessons(rows, filter({ view: 'review' }), '2026-11-28').map((r) => r.id)).toEqual(['due']);
    expect(filterLessons(rows, filter({ view: 'repeated' })).map((r) => r.id)).toEqual(['rep']);
    expect(filterLessons(rows, filter({ view: 'applied' })).map((r) => r.id)).toEqual(['done']);
  });

  it('keeps pinned lessons first and sorts by title or recurrence', () => {
    const rows = [lesson({ id: 'a', title: 'Zeta' }), lesson({ id: 'b', title: 'Alpha', isPinned: true })];
    expect(filterLessons(rows, filter({ sort: 'title' })).map((row) => row.id)).toEqual(['b', 'a']);

    const repeated = [lesson({ id: 'x', recurrenceCount: 1 }), lesson({ id: 'y', recurrenceCount: 5 })];
    expect(filterLessons(repeated, filter({ sort: 'recurrence' })).map((row) => row.id)).toEqual(['y', 'x']);
  });

  it('counts totals, pins, high impact, reviews, repeats and open actions', () => {
    const stats = lessonStats(
      [
        lesson({ reviewAt: '2026-11-20', actions: [emptyLessonAction('a'), { ...emptyLessonAction('b'), done: true }] }),
        lesson({ id: 'l2', isPinned: true, severity: 'low', reviewAt: '2027-01-01', recurrenceCount: 2 }),
        lesson({ id: 'l3', status: 'applied', recurrenceCount: 1, severity: 'medium' }),
        lesson({ id: 'l4', status: 'archived', reviewAt: '2026-11-01', severity: 'low' })
      ],
      '2026-11-28'
    );
    expect(stats).toEqual({
      total: 4,
      pinned: 1,
      high: 1,
      reviewDue: 1,
      repeated: 2,
      applied: 1,
      openActions: 1
    });
  });

  it('turns review dates into calendar chips, skipping archived lessons', () => {
    const chips = lessonCalendarChips([
      lesson(),
      lesson({ id: 'l2', reviewAt: '2026-12-10' }),
      lesson({ id: 'l3', reviewAt: '2026-12-11', status: 'archived' })
    ]);
    expect(chips).toHaveLength(1);
    expect(chips[0]).toMatchObject({ lessonId: 'l2', date: '2026-12-10' });
  });

  it('flags reviews that are due today or earlier', () => {
    expect(isReviewDue(lesson({ reviewAt: '2026-11-28' }), '2026-11-28')).toBe(true);
    expect(isReviewDue(lesson({ reviewAt: '2026-11-29' }), '2026-11-28')).toBe(false);
    expect(isReviewDue(lesson({ reviewAt: '2026-11-01', status: 'archived' }), '2026-11-28')).toBe(false);
    expect(isReviewDue(lesson(), '2026-11-28')).toBe(false);
  });

  it('computes action progress and review dates', () => {
    expect(actionProgress({ actions: [] })).toEqual({ done: 0, total: 0 });
    expect(
      actionProgress({ actions: [{ ...emptyLessonAction('a'), done: true }, emptyLessonAction('b')] })
    ).toEqual({ done: 1, total: 2 });
    expect(nextReviewIso(30, new Date(2026, 10, 28))).toBe('2026-12-28');
    expect(nextReviewIso(90, new Date(2026, 10, 28))).toBe('2027-02-26');
  });

  it('requires a title and gives every action a stable id', () => {
    expect(validateLessonDraft(emptyLessonDraft())).toEqual({ title: true });
    expect(validateLessonDraft({ ...emptyLessonDraft(), title: '  A lesson ' })).toEqual({});
    const action = emptyLessonAction('do it');
    expect(action.id).toBeTruthy();
    expect(emptyLessonAction().id).not.toBe(action.id);
  });

  it('labels and colours custom categories and sources', () => {
    const taxonomy: LessonTaxonomy[] = [
      {
        id: 'cat-1',
        kind: 'category',
        name: 'Client work',
        color: '#123456',
        position: 1,
        createdAt: '2026-01-01T00:00:00Z',
        updatedAt: '2026-01-01T00:00:00Z'
      },
      {
        id: 'src-1',
        kind: 'source',
        name: 'Podcast',
        color: '#94A3B8',
        position: 1,
        createdAt: '2026-01-01T00:00:00Z',
        updatedAt: '2026-01-01T00:00:00Z'
      }
    ];
    expect(lessonCategoryLabel('cat-1', taxonomy)).toBe('Client work');
    expect(lessonCategoryColor('cat-1', taxonomy)).toBe('#123456');
    expect(lessonCategoryColor('gone', taxonomy)).toBe('#94A3B8');
    expect(lessonSourceLabel('src-1', taxonomy)).toBe('Podcast');
    expect(lessonSourceLabel('gone', taxonomy)).toBe(lessonSourceLabel('other'));
    expect(filterLessons([lesson({ category: 'cat-1' })], filter({ category: 'cat-1' }))).toHaveLength(1);
  });
});
