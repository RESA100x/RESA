import { Check, Clock3, Lightbulb, ListCheck, Pin, Repeat } from '../components/icons';
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { t } from '../i18n';
import { createEmptyContactDraft } from '../phonebook/contact-model';
import { useContacts } from '../phonebook/useContacts';
import { useProjects } from '../projects/useProjects';
import { LessonsDialog } from './LessonsDialog';
import {
  displayLessonDate,
  isReviewDue,
  lessonCategoryColor,
  lessonCategoryLabel,
  lessonStats,
  todayIsoDate,
  type Lesson
} from './lesson-model';
import { useLessons } from './useLessons';
import './lessons.css';

const BOARD_MIN_WIDTH = 320;

/** Pinned first, then the most recently touched. */
function shelfOf(lessons: Lesson[]): Lesson[] {
  return [...lessons]
    .filter((lesson) => lesson.status !== 'archived')
    .sort((a, b) => {
      if (a.isPinned !== b.isPinned) return a.isPinned ? -1 : 1;
      return b.updatedAt.localeCompare(a.updatedAt);
    });
}

export function LessonsWidget({ readOnly = false, mobile = false }: { readOnly?: boolean; mobile?: boolean }) {
  const {
    lessons,
    taxonomy,
    reload,
    createLesson,
    updateLesson,
    deleteLesson,
    logRecurrence,
    createTaxonomy,
    updateTaxonomy,
    deleteTaxonomy
  } = useLessons();
  const { projects, createProject } = useProjects();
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

  const today = todayIsoDate();
  const stats = lessonStats(lessons.data, today);
  const shelf = shelfOf(lessons.data);
  const focus = shelf[0] ?? null;
  const count = lessons.data.length;
  const failed = lessons.status === 'error';
  const ready = lessons.status === 'ready';
  const detail = failed ? (lessons.message ?? t('lessons.readError')) : t('lessons.count', { count });

  function openDialog(id: string | null) {
    if (readOnly) return;
    setOpenId(id);
    setOpen(true);
  }

  const dialogElement = (
    <LessonsDialog
      key={openId ?? 'archive'}
      inline={mobile}
      readOnly={readOnly}
      resource={lessons}
      projects={projects.data}
      contacts={contacts.data}
      taxonomy={taxonomy}
      initialLessonId={openId}
      restoreFocusRef={tileRef}
      onRetry={reload}
      onClose={() => setOpen(false)}
      onCreate={createLesson}
      onUpdate={updateLesson}
      onDelete={deleteLesson}
      onLogRecurrence={logRecurrence}
      onCreateTaxonomy={createTaxonomy}
      onUpdateTaxonomy={updateTaxonomy}
      onDeleteTaxonomy={deleteTaxonomy}
      onCreateProject={(name) => createProject({ name })}
      onCreateContact={(name, phone) => createContact({ ...createEmptyContactDraft(), name, phone })}
    />
  );
  const dialog = open ? dialogElement : null;

  if (mobile) {
    return <div className="widget-content lessons-widget">{dialogElement}</div>;
  }

  return (
    <div className="widget-content lessons-widget" ref={rootRef}>
      {wide ? (
        <div className="lessons-board">
          <header className="lessons-board__head">
            <span className="lessons-board__badge" aria-hidden="true">
              <Lightbulb size={18} />
            </span>
            <div className="lessons-board__title">
              <span className="lessons-board__label">{t('widget.lessons.name')}</span>
              <strong>{t('lessons.count', { count })}</strong>
            </div>
            {stats.reviewDue > 0 ? (
              <span className="lessons-board__alert">
                <Clock3 size={12} aria-hidden="true" />
                {t('lessons.heroReview', { count: stats.reviewDue })}
              </span>
            ) : null}
          </header>

          {focus ? (
            <button
              type="button"
              className="lessons-focus"
              style={{ '--lesson-color': lessonCategoryColor(focus.category, taxonomy) } as CSSProperties}
              disabled={readOnly}
              onClick={() => openDialog(focus.id)}
            >
              <span className="lessons-focus__kicker">
                {focus.isPinned ? <Pin aria-hidden="true" /> : null}
                {t('lessons.focusKicker')}
              </span>
              <strong className="lessons-focus__title">{focus.title}</strong>
              {focus.summary || focus.body ? (
                <span className="lessons-focus__summary">{focus.summary || focus.body}</span>
              ) : null}
              <span className="lessons-focus__meta">
                <em className="lessons-focus__chip">{lessonCategoryLabel(focus.category, taxonomy)}</em>
                {focus.reviewAt ? (
                  <em className={isReviewDue(focus, today) ? 'is-due' : undefined}>
                    <Clock3 aria-hidden="true" />
                    {displayLessonDate(focus.reviewAt)}
                  </em>
                ) : null}
                {focus.recurrenceCount > 0 ? (
                  <em className="is-repeat">
                    <Repeat aria-hidden="true" />
                    {focus.recurrenceCount}
                  </em>
                ) : null}
              </span>
              <span className="lessons-focus__glow" aria-hidden="true" />
            </button>
          ) : (
            <p className="lessons-board__empty">
              {failed ? detail : ready ? t('lessons.empty') : t('lessons.loading')}
            </p>
          )}

          <div className="lessons-board__stats">
            <span>
              <Clock3 aria-hidden="true" />
              <b>{stats.reviewDue}</b>
              {t('lessons.statReviewDue')}
            </span>
            <span>
              <ListCheck aria-hidden="true" />
              <b>{stats.openActions}</b>
              {t('lessons.statActions')}
            </span>
            <span>
              <Check aria-hidden="true" />
              <b>{stats.applied}</b>
              {t('lessons.statApplied')}
            </span>
          </div>

          <button
            type="button"
            className="lessons-board__open"
            disabled={readOnly}
            onClick={() => openDialog(null)}
          >
            <Lightbulb size={16} aria-hidden="true" />
            {t('lessons.openArchive')}
          </button>
        </div>
      ) : (
        <button
          ref={tileRef}
          type="button"
          className="lessons-tile"
          data-testid="lessons-tile"
          disabled={readOnly}
          aria-label={readOnly ? t('lessons.tileReadOnly', { count }) : t('lessons.openTile', { count })}
          title={detail}
          onClick={() => openDialog(null)}
        >
          <span className="lessons-tile__top">
            <span className="lessons-tile__plate" aria-hidden="true">
              <Lightbulb size={15} />
            </span>
            <span className="lessons-tile__count">{failed ? '!' : ready ? count : '…'}</span>
          </span>
          <span className="lessons-tile__title">{focus?.title ?? t('widget.lessons.name')}</span>
          <span className="lessons-tile__foot">
            {stats.reviewDue > 0 ? (
              <em className="is-due">
                <Clock3 size={11} aria-hidden="true" />
                {t('lessons.heroReview', { count: stats.reviewDue })}
              </em>
            ) : (
              <em>{ready ? t('lessons.tileHint', { count }) : t('lessons.loading')}</em>
            )}
          </span>
        </button>
      )}

      {dialog}
    </div>
  );
}