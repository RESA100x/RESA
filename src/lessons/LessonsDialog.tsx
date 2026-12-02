import {
  AlertTriangle,
  CalendarDays,
  Check,
  ChevronLeft,
  ChevronRight,
  Clock3,
  Lightbulb,
  ListCheck,
  Pencil,
  Pin,
  Plus,
  Repeat,
  Search,
  Trash2,
  UserCircle,
  X
} from '../components/icons';
import { useId, useState, type CSSProperties, type RefObject } from 'react';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { CategorySelect } from '../components/CategorySelect';
import { DatePicker } from '../components/DatePicker';
import { Dialog } from '../components/Dialog';
import { FilterSelect } from '../components/FilterSelect';
import { Select } from '../components/Select';
import { t } from '../i18n';
import { isRtl } from '../i18n';
import type { Contact } from '../phonebook/contact-model';
import type { Project } from '../projects/project-model';
import {
  LESSON_CATEGORIES,
  LESSON_CATEGORY_COLORS,
  LESSON_SEVERITIES,
  LESSON_SEVERITY_COLORS,
  LESSON_SOURCES,
  LESSON_STATUSES,
  LESSON_STATUS_COLORS,
  LESSON_VISIBILITIES,
  actionProgress,
  displayLessonDate,
  emptyLessonAction,
  emptyLessonDraft,
  filterLessons,
  isReviewDue,
  lessonCategoryColor,
  lessonCategoryKey,
  lessonCategoryLabel,
  lessonSeverityKey,
  lessonSourceKey,
  lessonSourceLabel,
  lessonStats,
  lessonStatusKey,
  lessonToDraft,
  lessonVisibilityKey,
  nextReviewIso,
  todayIsoDate,
  validateLessonDraft,
  type Lesson,
  type LessonDraft,
  type LessonFilter,
  type LessonTaxonomy,
  type LessonTaxonomyDraft,
  type LessonView
} from './lesson-model';
import type { LessonsResource } from './useLessons';
import './lessons.css';

type Props = {
  inline?: boolean;
  readOnly?: boolean;
  resource: LessonsResource;
  projects?: Project[];
  contacts?: Contact[];
  taxonomy?: LessonTaxonomy[];
  initialLessonId?: string | null;
  restoreFocusRef?: RefObject<HTMLElement | null>;
  onRetry(): void;
  onCreate(draft: LessonDraft): Promise<unknown>;
  onUpdate(lesson: Lesson, draft: LessonDraft): Promise<unknown>;
  onDelete(lesson: Lesson): Promise<unknown>;
  onLogRecurrence(lesson: Lesson): Promise<unknown>;
  onCreateTaxonomy?(draft: LessonTaxonomyDraft): Promise<LessonTaxonomy>;
  onUpdateTaxonomy?(id: string, draft: LessonTaxonomyDraft): Promise<LessonTaxonomy>;
  onDeleteTaxonomy?(id: string): Promise<unknown>;
  onCreateProject?(name: string): Promise<Project>;
  onCreateContact?(name: string, phone: string): Promise<Contact>;
  onClose(): void;
};

type View = { type: 'list' } | { type: 'detail'; id: string } | { type: 'form'; lesson: Lesson | null };

function message(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? (error.message as string)
    : t('common.opFailed');
}

function parseTags(value: string) {
  return value
    .split(/[,،]/)
    .map((tag) => tag.trim())
    .filter((tag, index, all) => tag.length > 0 && all.indexOf(tag) === index);
}

const VIEWS: LessonView[] = ['all', 'pinned', 'review', 'repeated', 'applied'];

export function LessonsDialog({
  inline = false,
  readOnly = false,
  resource,
  projects = [],
  contacts = [],
  taxonomy = [],
  initialLessonId = null,
  restoreFocusRef,
  onRetry,
  onCreate,
  onUpdate,
  onDelete,
  onLogRecurrence,
  onCreateTaxonomy,
  onUpdateTaxonomy,
  onDeleteTaxonomy,
  onCreateProject,
  onCreateContact,
  onClose
}: Props) {
  const titleId = useId();
  const [view, setView] = useState<View>(() =>
    initialLessonId ? { type: 'detail', id: initialLessonId } : { type: 'list' }
  );
  const [filter, setFilter] = useState<LessonFilter>({
    query: '',
    view: 'all',
    category: 'all',
    severity: 'all',
    visibility: 'all',
    sort: 'updated'
  });
  const [confirmDelete, setConfirmDelete] = useState<Lesson | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const lessons = resource.data;
  const today = todayIsoDate();
  const stats = lessonStats(lessons, today);
  const visible = filterLessons(lessons, filter, today);
  const selected = view.type === 'detail' ? lessons.find((lesson) => lesson.id === view.id) ?? null : null;

  async function remove(lesson: Lesson) {
    setBusy(true);
    setError('');
    try {
      await onDelete(lesson);
      setConfirmDelete(null);
      setView({ type: 'list' });
    } catch (failure) {
      setConfirmDelete(null);
      setError(message(failure));
    } finally {
      setBusy(false);
    }
  }

  async function quickUpdate(lesson: Lesson, patch: Partial<LessonDraft>) {
    setBusy(true);
    setError('');
    try {
      await onUpdate(lesson, { ...lessonToDraft(lesson), ...patch });
    } catch (failure) {
      setError(message(failure));
    } finally {
      setBusy(false);
    }
  }

  async function logRecurrence(lesson: Lesson) {
    setBusy(true);
    setError('');
    try {
      await onLogRecurrence(lesson);
    } catch (failure) {
      setError(message(failure));
    } finally {
      setBusy(false);
    }
  }

  const headerActions = inline ? undefined : (
    <button type="button" aria-label={t('common.close')} className="good-icon-button" onClick={onClose}>
      <X aria-hidden="true" />
    </button>
  );

  const counts: Record<LessonView, number> = {
    all: lessons.length,
    pinned: stats.pinned,
    review: stats.reviewDue,
    repeated: stats.repeated,
    applied: stats.applied
  };

  return (
    <>
      <Dialog
        title={t('lessons.title')}
        ariaLabelledBy={titleId}
        inline={inline}
        isTopLayer={!confirmDelete}
        restoreFocusRef={restoreFocusRef}
        onRequestClose={onClose}
        className="lessons-dialog"
        headerActions={headerActions}
      >
        {view.type === 'form' ? (
          <LessonForm
            lesson={view.lesson}
            projects={projects}
            contacts={contacts}
            taxonomy={taxonomy}
            busy={busy}
            onCreateTaxonomy={onCreateTaxonomy}
            onUpdateTaxonomy={onUpdateTaxonomy}
            onDeleteTaxonomy={onDeleteTaxonomy}
            onCreateProject={onCreateProject}
            onCreateContact={onCreateContact}
            onCancel={() => setView(view.lesson ? { type: 'detail', id: view.lesson.id } : { type: 'list' })}
            onSubmit={async (draft) => {
              setBusy(true);
              setError('');
              try {
                if (view.lesson) {
                  await onUpdate(view.lesson, draft);
                  setView({ type: 'detail', id: view.lesson.id });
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
            error={error}
          />
        ) : view.type === 'detail' && selected ? (
          <LessonDetail
            lesson={selected}
            projects={projects}
            contacts={contacts}
            taxonomy={taxonomy}
            readOnly={readOnly}
            busy={busy}
            error={error}
            today={today}
            onBack={() => setView({ type: 'list' })}
            onEdit={() => setView({ type: 'form', lesson: selected })}
            onDelete={() => setConfirmDelete(selected)}
            onToggleAction={(actionId) =>
              void quickUpdate(selected, {
                actions: selected.actions.map((action) =>
                  action.id === actionId ? { ...action, done: !action.done } : action
                )
              })
            }
            onStatus={(status) => void quickUpdate(selected, { status })}
            onPin={() => void quickUpdate(selected, { isPinned: !selected.isPinned })}
            onReviewed={() => void quickUpdate(selected, { reviewAt: nextReviewIso(30) })}
            onRecurrence={() => void logRecurrence(selected)}
          />
        ) : (
          <>
            <section className="lesson-hero">
              <div className="lesson-hero__main">
                <span className="lesson-hero__badge" aria-hidden="true">
                  <Lightbulb size={20} />
                </span>
                <div>
                  <span className="lesson-hero__label">{t('lessons.statTotal')}</span>
                  <strong>{stats.total}</strong>
                  <span className="lesson-hero__sub">
                    {t('lessons.heroSub', {
                      applied: stats.applied,
                      actions: stats.openActions
                    })}
                  </span>
                </div>
              </div>
              <div className="lesson-hero__side">
                {stats.reviewDue > 0 ? (
                  <span className="lesson-hero__alert">
                    <Clock3 size={14} aria-hidden="true" />
                    {t('lessons.heroReview', { count: stats.reviewDue })}
                  </span>
                ) : (
                  <span className="lesson-hero__calm">
                    <Check size={14} aria-hidden="true" />
                    {t('lessons.heroCalm')}
                  </span>
                )}
                {stats.repeated > 0 ? (
                  <span className="lesson-hero__repeat">
                    <Repeat size={13} aria-hidden="true" />
                    {t('lessons.heroRepeated', { count: stats.repeated })}
                  </span>
                ) : null}
              </div>
            </section>

            <div className="lessons-toolbar">
              <label className="lessons-search">
                <Search aria-hidden="true" />
                <input
                  type="search"
                  value={filter.query}
                  placeholder={t('lessons.searchPlaceholder')}
                  aria-label={t('lessons.searchPlaceholder')}
                  onChange={(event) => setFilter((current) => ({ ...current, query: event.target.value }))}
                />
              </label>
              <button
                type="button"
                className="good-button good-button--primary lessons-add"
                disabled={readOnly}
                onClick={() => setView({ type: 'form', lesson: null })}
              >
                <Plus aria-hidden="true" />
                {t('lessons.add')}
              </button>
            </div>

            <div className="lesson-seg" role="group" aria-label={t('lessons.views')}>
              {VIEWS.map((value) => (
                <button
                  key={value}
                  type="button"
                  className={filter.view === value ? 'is-active' : undefined}
                  aria-pressed={filter.view === value}
                  onClick={() => setFilter((current) => ({ ...current, view: value }))}
                >
                  {t(`lessons.view.${value}`)}
                  <em>{counts[value]}</em>
                </button>
              ))}
            </div>

            <div className="lessons-filters">
              <FilterSelect
                label={t('lessons.filterCategory')}
                ariaLabel={t('lessons.filterCategory')}
                value={filter.category}
                onChange={(value) =>
                  setFilter((current) => ({ ...current, category: value as LessonFilter['category'] }))
                }
                options={[
                  { value: 'all', label: t('lessons.filterAll') },
                  ...LESSON_CATEGORIES.map((category) => ({
                    value: category,
                    label: t(lessonCategoryKey(category)),
                    color: LESSON_CATEGORY_COLORS[category]
                  })),
                  ...taxonomy
                    .filter((row) => row.kind === 'category')
                    .map((row) => ({ value: row.id, label: row.name, color: row.color }))
                ]}
              />
              <FilterSelect
                label={t('lessons.filterSeverity')}
                ariaLabel={t('lessons.filterSeverity')}
                value={filter.severity}
                onChange={(value) =>
                  setFilter((current) => ({ ...current, severity: value as LessonFilter['severity'] }))
                }
                options={[
                  { value: 'all', label: t('lessons.filterAll') },
                  ...LESSON_SEVERITIES.map((severity) => ({
                    value: severity,
                    label: t(lessonSeverityKey(severity)),
                    color: LESSON_SEVERITY_COLORS[severity]
                  }))
                ]}
              />
              <FilterSelect
                label={t('lessons.filterVisibility')}
                ariaLabel={t('lessons.filterVisibility')}
                value={filter.visibility}
                onChange={(value) =>
                  setFilter((current) => ({ ...current, visibility: value as LessonFilter['visibility'] }))
                }
                options={[
                  { value: 'all', label: t('lessons.filterAll') },
                  ...LESSON_VISIBILITIES.map((visibility) => ({
                    value: visibility,
                    label: t(lessonVisibilityKey(visibility))
                  }))
                ]}
              />
              <FilterSelect
                label={t('lessons.sortBy')}
                ariaLabel={t('lessons.sortBy')}
                value={filter.sort}
                onChange={(value) => setFilter((current) => ({ ...current, sort: value as LessonFilter['sort'] }))}
                options={[
                  { value: 'updated', label: t('lessons.sortUpdated') },
                  { value: 'occurred', label: t('lessons.sortOccurred') },
                  { value: 'recurrence', label: t('lessons.sortRecurrence') },
                  { value: 'title', label: t('lessons.sortTitle') }
                ]}
              />
            </div>

            {error ? <p className="lessons-error" role="alert">{error}</p> : null}
            {resource.status === 'error' ? (
              <div className="lessons-notice" role="alert">
                <span>{resource.message ?? t('lessons.readError')}</span>
                <button type="button" className="good-button" onClick={onRetry}>
                  {t('common.retry')}
                </button>
              </div>
            ) : null}

            {resource.status === 'loading' && lessons.length === 0 ? (
              <p className="lessons-empty">{t('lessons.loading')}</p>
            ) : visible.length === 0 ? (
              <div className="lessons-empty">
                <Lightbulb size={34} aria-hidden="true" />
                <p>{lessons.length === 0 ? t('lessons.empty') : t('lessons.noResults')}</p>
                {lessons.length === 0 ? (
                  <button
                    type="button"
                    className="good-button good-button--primary"
                    disabled={readOnly}
                    onClick={() => setView({ type: 'form', lesson: null })}
                  >
                    {t('lessons.addFirst')}
                  </button>
                ) : null}
              </div>
            ) : (
              <ul className="lessons-list">
                {visible.map((lesson) => {
                  const progress = actionProgress(lesson);
                  const due = isReviewDue(lesson, today);
                  return (
                    <li key={lesson.id}>
                      <button
                        type="button"
                        className="lesson-row"
                        style={{ '--lesson-color': lessonCategoryColor(lesson.category, taxonomy) } as CSSProperties}
                        onClick={() => setView({ type: 'detail', id: lesson.id })}
                      >
                        <span className="lesson-row__head">
                          <span className="lesson-row__title">
                            {lesson.isPinned ? <Pin aria-hidden="true" /> : null}
                            {lesson.title}
                          </span>
                          <span className="lesson-row__badges">
                            <span className="lesson-badge lesson-badge--category">
                              {lessonCategoryLabel(lesson.category, taxonomy)}
                            </span>
                            <span
                              className="lesson-badge lesson-badge--severity"
                              style={{ color: LESSON_SEVERITY_COLORS[lesson.severity] }}
                            >
                              {t(lessonSeverityKey(lesson.severity))}
                            </span>
                            <span
                              className="lesson-badge lesson-badge--status"
                              style={{ color: LESSON_STATUS_COLORS[lesson.status] }}
                            >
                              {t(lessonStatusKey(lesson.status))}
                            </span>
                            {lesson.recurrenceCount > 0 ? (
                              <span className="lesson-badge lesson-badge--repeat">
                                <Repeat aria-hidden="true" />
                                {t('lessons.repeatCount', { count: lesson.recurrenceCount })}
                              </span>
                            ) : null}
                          </span>
                        </span>
                        {lesson.summary ? <span className="lesson-row__summary">{lesson.summary}</span> : null}
                        <span className="lesson-row__meta">
                          <span>{lessonSourceLabel(lesson.sourceType, taxonomy)}</span>
                          {lesson.occurredAt ? (
                            <span>{t('lessons.metaOccurred', { date: displayLessonDate(lesson.occurredAt) })}</span>
                          ) : null}
                          {lesson.reviewAt ? (
                            <span className={`lesson-row__review${due ? ' is-due' : ''}`}>
                              <Clock3 aria-hidden="true" />
                              {t('lessons.metaReview', { date: displayLessonDate(lesson.reviewAt) })}
                            </span>
                          ) : null}
                          {progress.total > 0 ? (
                            <span className="lesson-row__actions">
                              <ListCheck aria-hidden="true" />
                              {t('lessons.actionProgress', { done: progress.done, total: progress.total })}
                            </span>
                          ) : null}
                          {lesson.tags.map((tag) => (
                            <span key={tag} className="lesson-tag">#{tag}</span>
                          ))}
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
          title={t('lessons.confirmDelete.title')}
          description={t('lessons.confirmDelete.body', { title: confirmDelete.title })}
          tone="danger"
          confirmLabel={t('common.delete')}
          busyLabel={t('common.saving')}
          busy={busy}
          isTopLayer
          onCancel={() => setConfirmDelete(null)}
          onConfirm={() => void remove(confirmDelete)}
        />
      ) : null}
    </>
  );
}
function LessonDetail({
  lesson,
  projects,
  contacts,
  taxonomy,
  readOnly,
  busy,
  error,
  today,
  onBack,
  onEdit,
  onDelete,
  onToggleAction,
  onStatus,
  onPin,
  onReviewed,
  onRecurrence
}: {
  lesson: Lesson;
  projects: Project[];
  contacts: Contact[];
  taxonomy: LessonTaxonomy[];
  readOnly: boolean;
  busy: boolean;
  error: string;
  today: string;
  onBack(): void;
  onEdit(): void;
  onDelete(): void;
  onToggleAction(actionId: string): void;
  onStatus(status: Lesson['status']): void;
  onPin(): void;
  onReviewed(): void;
  onRecurrence(): void;
}) {
  const progress = actionProgress(lesson);
  const due = isReviewDue(lesson, today);
  const project = lesson.projectId ? projects.find((row) => row.id === lesson.projectId) ?? null : null;
  const contact = lesson.contactId ? contacts.find((row) => row.id === lesson.contactId) ?? null : null;

  return (
    <div
      className="lesson-detail"
      style={{ '--lesson-color': lessonCategoryColor(lesson.category, taxonomy) } as CSSProperties}
    >
      <button type="button" className="lesson-back" onClick={onBack}>
        {isRtl() ? <ChevronRight aria-hidden="true" /> : <ChevronLeft aria-hidden="true" />}
        {t('lessons.backToList')}
      </button>

      <header className="lesson-detail__head">
        <div className="lesson-detail__title">
          <h3>
            {lesson.isPinned ? <Pin aria-hidden="true" /> : null}
            {lesson.title}
          </h3>
          <div className="lesson-detail__badges">
            <span className="lesson-badge lesson-badge--category">
              {lessonCategoryLabel(lesson.category, taxonomy)}
            </span>
            <span className="lesson-badge" style={{ color: LESSON_SEVERITY_COLORS[lesson.severity] }}>
              {t(lessonSeverityKey(lesson.severity))}
            </span>
            <span className="lesson-badge" style={{ color: LESSON_STATUS_COLORS[lesson.status] }}>
              {t(lessonStatusKey(lesson.status))}
            </span>
            <span className="lesson-badge">{t(lessonVisibilityKey(lesson.visibility))}</span>
            {lesson.recurrenceCount > 0 ? (
              <span className="lesson-badge lesson-badge--repeat">
                <Repeat aria-hidden="true" />
                {t('lessons.repeatCount', { count: lesson.recurrenceCount })}
              </span>
            ) : null}
          </div>
        </div>
      </header>

      {lesson.summary ? <p className="lesson-detail__summary">{lesson.summary}</p> : null}
      {lesson.body ? <div className="lesson-detail__body">{lesson.body}</div> : null}

      {lesson.actions.length > 0 ? (
        <section className="lesson-actions">
          <header>
            <h4>
              <ListCheck aria-hidden="true" />
              {t('lessons.actions.title')}
            </h4>
            <span>{t('lessons.actionProgress', { done: progress.done, total: progress.total })}</span>
          </header>
          <ul>
            {lesson.actions.map((action) => (
              <li key={action.id} className={action.done ? 'is-done' : undefined}>
                <label className="lesson-action">
                  <input
                    type="checkbox"
                    checked={action.done}
                    disabled={readOnly || busy}
                    onChange={() => onToggleAction(action.id)}
                  />
                  <span className="lesson-action__box" aria-hidden="true">
                    <Check />
                  </span>
                  <span>{action.text}</span>
                </label>
              </li>
            ))}
          </ul>
        </section>
      ) : null}

      <section className="lesson-repeat">
        <div className="lesson-repeat__text">
          <h4>
            <Repeat aria-hidden="true" />
            {t('lessons.repeat.title')}
          </h4>
          <p>
            {lesson.recurrenceCount > 0
              ? lesson.lastOccurredAt
                ? t('lessons.repeat.body', {
                    count: lesson.recurrenceCount,
                    date: displayLessonDate(lesson.lastOccurredAt)
                  })
                : t('lessons.repeat.bodyNoDate', { count: lesson.recurrenceCount })
              : t('lessons.repeat.none')}
          </p>
        </div>
        {!readOnly ? (
          <button type="button" className="good-button" disabled={busy} onClick={onRecurrence}>
            <Plus aria-hidden="true" />
            {t('lessons.repeat.log')}
          </button>
        ) : null}
      </section>

      <dl className="lesson-detail__meta">
        <div>
          <dt>{t('lessons.sourceType')}</dt>
          <dd>{lessonSourceLabel(lesson.sourceType, taxonomy)}</dd>
        </div>
        {project ? (
          <div>
            <dt>{t('lessons.form.project')}</dt>
            <dd>{project.name}</dd>
          </div>
        ) : null}
        {contact ? (
          <div>
            <dt>{t('lessons.form.contact')}</dt>
            <dd className="lesson-detail__contact">
              <UserCircle aria-hidden="true" />
              {contact.name}
            </dd>
          </div>
        ) : null}
        {lesson.occurredAt ? (
          <div>
            <dt>{t('lessons.occurredAt')}</dt>
            <dd>{displayLessonDate(lesson.occurredAt)}</dd>
          </div>
        ) : null}
        {lesson.reviewAt ? (
          <div>
            <dt>{t('lessons.reviewAt')}</dt>
            <dd className={`lesson-detail__review${due ? ' is-due' : ''}`}>
              <CalendarDays aria-hidden="true" />
              {displayLessonDate(lesson.reviewAt)}
              {due ? <em>{t('lessons.reviewDue')}</em> : null}
            </dd>
          </div>
        ) : null}
        {lesson.author ? (
          <div>
            <dt>{t('lessons.author')}</dt>
            <dd>{lesson.author}</dd>
          </div>
        ) : null}
        {lesson.sourceRef ? (
          <div>
            <dt>{t('lessons.sourceRef')}</dt>
            <dd>{lesson.sourceRef}</dd>
          </div>
        ) : null}
      </dl>

      {lesson.tags.length > 0 ? (
        <div className="lesson-detail__tags">
          {lesson.tags.map((tag) => (
            <span key={tag} className="lesson-tag">#{tag}</span>
          ))}
        </div>
      ) : null}

      {error ? <p className="lessons-error" role="alert">{error}</p> : null}

      {!readOnly ? (
        <div className="lesson-detail__actions">
          <div className="lesson-detail__quick">
            {due ? (
              <button type="button" className="good-button" disabled={busy} onClick={onReviewed}>
                <Check aria-hidden="true" />
                {t('lessons.markReviewed')}
              </button>
            ) : null}
            <button
              type="button"
              className={`good-button${lesson.status === 'applied' ? ' is-on' : ''}`}
              disabled={busy}
              onClick={() => onStatus(lesson.status === 'applied' ? 'open' : 'applied')}
            >
              <Check aria-hidden="true" />
              {lesson.status === 'applied' ? t('lessons.reopen') : t('lessons.markApplied')}
            </button>
            <button
              type="button"
              className={`good-button${lesson.status === 'archived' ? ' is-on' : ''}`}
              disabled={busy}
              onClick={() => onStatus(lesson.status === 'archived' ? 'open' : 'archived')}
            >
              {lesson.status === 'archived' ? t('lessons.restore') : t('lessons.archive')}
            </button>
            <button
              type="button"
              className={`good-button${lesson.isPinned ? ' is-on' : ''}`}
              disabled={busy}
              onClick={onPin}
            >
              <Pin aria-hidden="true" />
              {lesson.isPinned ? t('lessons.unpin') : t('lessons.pin')}
            </button>
          </div>
          <div className="lesson-detail__edit">
            <button type="button" className="good-button" disabled={busy} onClick={onEdit}>
              <Pencil aria-hidden="true" />
              {t('lessons.edit')}
            </button>
            <button type="button" className="good-button good-button--danger" disabled={busy} onClick={onDelete}>
              <Trash2 aria-hidden="true" />
              {t('common.delete')}
            </button>
          </div>
        </div>
      ) : null}
    </div>
  );
}

function LessonForm({
  lesson,
  projects,
  contacts,
  taxonomy,
  busy,
  error,
  onCreateTaxonomy,
  onUpdateTaxonomy,
  onDeleteTaxonomy,
  onCreateProject,
  onCreateContact,
  onCancel,
  onSubmit
}: {
  lesson: Lesson | null;
  projects: Project[];
  contacts: Contact[];
  taxonomy: LessonTaxonomy[];
  busy: boolean;
  error: string;
  onCreateTaxonomy?: (draft: LessonTaxonomyDraft) => Promise<LessonTaxonomy>;
  onUpdateTaxonomy?: (id: string, draft: LessonTaxonomyDraft) => Promise<LessonTaxonomy>;
  onDeleteTaxonomy?: (id: string) => Promise<unknown>;
  onCreateProject?: (name: string) => Promise<Project>;
  onCreateContact?: (name: string, phone: string) => Promise<Contact>;
  onCancel(): void;
  onSubmit(draft: LessonDraft): void | Promise<void>;
}) {
  const [form, setForm] = useState<LessonDraft>(() => (lesson ? lessonToDraft(lesson) : emptyLessonDraft()));
  const [tagsText, setTagsText] = useState(() => (lesson ? lesson.tags.join('، ') : ''));
  const [errors, setErrors] = useState<{ title?: boolean }>({});
  const [openPicker, setOpenPicker] = useState('');
  const [quickAdd, setQuickAdd] = useState<'' | 'project' | 'contact'>('');
  const [quickName, setQuickName] = useState('');
  const [quickPhone, setQuickPhone] = useState('');
  const [quickBusy, setQuickBusy] = useState(false);
  const [quickError, setQuickError] = useState('');
  const baseId = useId();

  const update = (patch: Partial<LessonDraft>) => setForm((current) => ({ ...current, ...patch }));
  const picker = (id: string) => ({
    open: openPicker === id,
    onOpenChange: (open: boolean) => setOpenPicker(open ? id : '')
  });

  function updateAction(id: string, patch: Partial<{ text: string; done: boolean }>) {
    update({
      actions: form.actions.map((action) => (action.id === id ? { ...action, ...patch } : action))
    });
  }

  function openQuickAdd(kind: 'project' | 'contact') {
    setQuickAdd(kind);
    setQuickName('');
    setQuickPhone('');
    setQuickError('');
  }

  async function saveQuickAdd() {
    const name = quickName.trim();
    if (!name) {
      setQuickError(t('lessons.form.quickAddNameRequired'));
      return;
    }
    setQuickBusy(true);
    setQuickError('');
    try {
      if (quickAdd === 'project' && onCreateProject) {
        const project = await onCreateProject(name);
        update({ projectId: project.id });
      } else if (quickAdd === 'contact' && onCreateContact) {
        const contact = await onCreateContact(name, quickPhone.trim());
        update({ contactId: contact.id });
      }
      setQuickAdd('');
    } catch (failure) {
      setQuickError(
        typeof failure === 'object' && failure !== null && 'message' in failure
          ? String((failure as { message: unknown }).message)
          : t('common.opFailed')
      );
    } finally {
      setQuickBusy(false);
    }
  }

  function submit() {
    const found = validateLessonDraft(form);
    setErrors(found);
    if (Object.keys(found).length > 0) return;
    void onSubmit({
      ...form,
      tags: parseTags(tagsText),
      actions: form.actions.filter((action) => action.text.trim().length > 0)
    });
  }

  return (
    <form
      className="lesson-form"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <div className="lesson-form__head">
        <button type="button" className="lesson-back" onClick={onCancel}>
          {isRtl() ? <ChevronRight aria-hidden="true" /> : <ChevronLeft aria-hidden="true" />}
          {t('lessons.backToList')}
        </button>
        <h3>{lesson ? t('lessons.form.editTitle') : t('lessons.form.createTitle')}</h3>
      </div>

      <fieldset className="lesson-section">
        <legend>{t('lessons.form.sectionStory')}</legend>
        <label className="lesson-field">
          <span>{t('lessons.form.title')}</span>
          <input
            type="text"
            value={form.title}
            autoFocus
            aria-invalid={errors.title || undefined}
            placeholder={t('lessons.form.titlePlaceholder')}
            onChange={(event) => update({ title: event.target.value })}
          />
          {errors.title ? <em className="lesson-field__error">{t('lessons.form.errorTitle')}</em> : null}
        </label>
        <label className="lesson-field">
          <span>{t('lessons.form.summary')}</span>
          <textarea
            rows={2}
            value={form.summary}
            placeholder={t('lessons.form.summaryPlaceholder')}
            onChange={(event) => update({ summary: event.target.value })}
          />
        </label>
        <label className="lesson-field">
          <span>{t('lessons.form.body')}</span>
          <textarea
            rows={6}
            value={form.body}
            placeholder={t('lessons.form.bodyPlaceholder')}
            onChange={(event) => update({ body: event.target.value })}
          />
        </label>
      </fieldset>

      <fieldset className="lesson-section">
        <legend>{t('lessons.form.sectionClassify')}</legend>
        <div className="lesson-form__grid">
          <CategorySelect
            id={`${baseId}-category`}
            label={t('lessons.form.category')}
            value={form.category}
            allowNone={false}
            lockedIds={LESSON_CATEGORIES}
            categories={[
              ...LESSON_CATEGORIES.map((category) => ({
                id: category,
                name: t(lessonCategoryKey(category)),
                color: LESSON_CATEGORY_COLORS[category]
              })),
              ...taxonomy
                .filter((row) => row.kind === 'category')
                .map((row) => ({ id: row.id, name: row.name, color: row.color }))
            ]}
            onChange={(value) => {
              if (value) update({ category: value });
            }}
            onCreate={(draft) =>
              onCreateTaxonomy
                ? onCreateTaxonomy({ kind: 'category', name: draft.name, color: draft.color })
                : Promise.reject(new Error(t('lessons.unavailable', { command: 'createLessonTaxonomy' })))
            }
            onUpdate={(id, draft) =>
              onUpdateTaxonomy
                ? onUpdateTaxonomy(id, { kind: 'category', name: draft.name, color: draft.color })
                : Promise.reject(new Error(t('lessons.unavailable', { command: 'updateLessonTaxonomy' })))
            }
            onDelete={(id) =>
              onDeleteTaxonomy
                ? onDeleteTaxonomy(id).then(() => undefined)
                : Promise.reject(new Error(t('lessons.unavailable', { command: 'deleteLessonTaxonomy' })))
            }
          />
          <CategorySelect
            id={`${baseId}-source`}
            label={t('lessons.form.sourceType')}
            value={form.sourceType}
            allowNone={false}
            showColor={false}
            lockedIds={LESSON_SOURCES}
            categories={[
              ...LESSON_SOURCES.map((source) => ({
                id: source,
                name: t(lessonSourceKey(source)),
                color: '#94A3B8' as const
              })),
              ...taxonomy
                .filter((row) => row.kind === 'source')
                .map((row) => ({ id: row.id, name: row.name, color: row.color }))
            ]}
            onChange={(value) => {
              if (value) update({ sourceType: value });
            }}
            onCreate={(draft) =>
              onCreateTaxonomy
                ? onCreateTaxonomy({ kind: 'source', name: draft.name })
                : Promise.reject(new Error(t('lessons.unavailable', { command: 'createLessonTaxonomy' })))
            }
            onUpdate={(id, draft) =>
              onUpdateTaxonomy
                ? onUpdateTaxonomy(id, { kind: 'source', name: draft.name })
                : Promise.reject(new Error(t('lessons.unavailable', { command: 'updateLessonTaxonomy' })))
            }
            onDelete={(id) =>
              onDeleteTaxonomy
                ? onDeleteTaxonomy(id).then(() => undefined)
                : Promise.reject(new Error(t('lessons.unavailable', { command: 'deleteLessonTaxonomy' })))
            }
          />
          <Select
            id={`${baseId}-severity`}
            label={t('lessons.form.severity')}
            value={form.severity}
            onChange={(value) => update({ severity: value as LessonDraft['severity'] })}
            options={LESSON_SEVERITIES.map((severity) => ({
              value: severity,
              label: t(lessonSeverityKey(severity)),
              color: LESSON_SEVERITY_COLORS[severity]
            }))}
          />
          <Select
            id={`${baseId}-status`}
            label={t('lessons.form.status')}
            value={form.status}
            onChange={(value) => update({ status: value as LessonDraft['status'] })}
            options={LESSON_STATUSES.map((status) => ({
              value: status,
              label: t(lessonStatusKey(status)),
              color: LESSON_STATUS_COLORS[status]
            }))}
          />
          <Select
            id={`${baseId}-visibility`}
            label={t('lessons.form.visibility')}
            value={form.visibility}
            onChange={(value) => update({ visibility: value as LessonDraft['visibility'] })}
            options={LESSON_VISIBILITIES.map((visibility) => ({
              value: visibility,
              label: t(lessonVisibilityKey(visibility))
            }))}
          />
        </div>
      </fieldset>

      <fieldset className="lesson-section">
        <legend>{t('lessons.form.sectionActions')}</legend>
        <p className="lesson-section__hint">{t('lessons.form.actionsHint')}</p>
        <div className="lesson-action-editor">
          {form.actions.map((action) => (
            <div key={action.id} className="lesson-action-editor__row">
              <label className="lesson-action">
                <input
                  type="checkbox"
                  checked={action.done}
                  onChange={(event) => updateAction(action.id, { done: event.target.checked })}
                />
                <span className="lesson-action__box" aria-hidden="true">
                  <Check />
                </span>
              </label>
              <input
                type="text"
                value={action.text}
                placeholder={t('lessons.form.actionPlaceholder')}
                onChange={(event) => updateAction(action.id, { text: event.target.value })}
              />
              <button
                type="button"
                className="good-icon-button"
                aria-label={t('lessons.form.removeAction')}
                onClick={() => update({ actions: form.actions.filter((row) => row.id !== action.id) })}
              >
                <X aria-hidden="true" />
              </button>
            </div>
          ))}
          <button
            type="button"
            className="lesson-action-editor__add"
            onClick={() => update({ actions: [...form.actions, emptyLessonAction()] })}
          >
            <Plus aria-hidden="true" />
            {t('lessons.form.addAction')}
          </button>
        </div>
      </fieldset>

      <fieldset className="lesson-section">
        <legend>{t('lessons.form.sectionTime')}</legend>
        <div className="lesson-form__grid">
          <DatePicker
            id={`${baseId}-occurred`}
            label={t('lessons.form.occurredAt')}
            value={form.occurredAt ?? ''}
            {...picker('occurred')}
            onChange={(value) => update({ occurredAt: value || null })}
          />
          <div className="lesson-review-field">
            <DatePicker
              id={`${baseId}-review`}
              label={t('lessons.form.reviewAt')}
              value={form.reviewAt ?? ''}
              {...picker('review')}
              onChange={(value) => update({ reviewAt: value || null })}
            />
            <div className="lesson-review-field__quick">
              {[30, 90, 180].map((days) => (
                <button
                  key={days}
                  type="button"
                  className="lesson-review-field__chip"
                  onClick={() => update({ reviewAt: nextReviewIso(days) })}
                >
                  {t('lessons.form.reviewIn', { days })}
                </button>
              ))}
            </div>
          </div>
          <div className="lesson-inline-picker">
            <Select
              id={`${baseId}-project`}
              label={t('lessons.form.project')}
              value={form.projectId ?? ''}
              onChange={(value) => update({ projectId: value === '' ? null : value })}
              options={[
                { value: '', label: t('lessons.form.projectNone') },
                ...projects.map((project) => ({ value: project.id, label: project.name }))
              ]}
            />
            {onCreateProject ? (
              <button
                type="button"
                className="lesson-inline-picker__add"
                aria-label={t('lessons.form.quickAddProject')}
                title={t('lessons.form.quickAddProject')}
                onClick={() => openQuickAdd('project')}
              >
                <Plus aria-hidden="true" />
              </button>
            ) : null}
          </div>
          <div className="lesson-inline-picker">
            <Select
              id={`${baseId}-contact`}
              label={t('lessons.form.contact')}
              searchable
              value={form.contactId ?? ''}
              onChange={(value) => update({ contactId: value === '' ? null : value })}
              options={[
                { value: '', label: t('lessons.form.contactNone') },
                ...contacts.map((contact) => ({ value: contact.id, label: contact.name }))
              ]}
            />
            {onCreateContact ? (
              <button
                type="button"
                className="lesson-inline-picker__add"
                aria-label={t('lessons.form.quickAddContact')}
                title={t('lessons.form.quickAddContact')}
                onClick={() => openQuickAdd('contact')}
              >
                <Plus aria-hidden="true" />
              </button>
            ) : null}
          </div>
          {quickAdd ? (
            <div className="lesson-quick-add" role="group" aria-label={t(`lessons.form.quickAdd${quickAdd === 'project' ? 'Project' : 'Contact'}`)}>
              <input
                type="text"
                autoFocus
                value={quickName}
                placeholder={t(quickAdd === 'project' ? 'lessons.form.quickAddProjectName' : 'lessons.form.quickAddContactName')}
                onChange={(event) => setQuickName(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault();
                    void saveQuickAdd();
                  }
                }}
              />
              {quickAdd === 'contact' ? (
                <input
                  type="tel"
                  value={quickPhone}
                  placeholder={t('lessons.form.quickAddContactPhone')}
                  onChange={(event) => setQuickPhone(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      event.preventDefault();
                      void saveQuickAdd();
                    }
                  }}
                />
              ) : null}
              <button type="button" className="good-button good-button--primary" disabled={quickBusy} onClick={() => void saveQuickAdd()}>
                {quickBusy ? t('common.saving') : t('lessons.form.quickAddSave')}
              </button>
              <button type="button" className="good-button" disabled={quickBusy} onClick={() => setQuickAdd('')}>
                {t('common.cancel')}
              </button>
              {quickError ? <em className="lesson-field__error">{quickError}</em> : null}
            </div>
          ) : null}
          <label className="lesson-field">
            <span>{t('lessons.form.author')}</span>
            <input
              type="text"
              value={form.author}
              placeholder={t('lessons.form.authorPlaceholder')}
              onChange={(event) => update({ author: event.target.value })}
            />
          </label>
          <label className="lesson-field">
            <span>{t('lessons.form.sourceRef')}</span>
            <input
              type="text"
              value={form.sourceRef}
              placeholder={t('lessons.form.sourceRefPlaceholder')}
              onChange={(event) => update({ sourceRef: event.target.value })}
            />
          </label>
        </div>
        <label className="lesson-field">
          <span>{t('lessons.form.tags')}</span>
          <input
            type="text"
            value={tagsText}
            placeholder={t('lessons.form.tagsPlaceholder')}
            onChange={(event) => setTagsText(event.target.value)}
          />
        </label>
        <label className="lesson-check">
          <input
            type="checkbox"
            checked={form.isPinned}
            onChange={(event) => update({ isPinned: event.target.checked })}
          />
          <span className="lesson-check__box" aria-hidden="true">
            <Check />
          </span>
          {t('lessons.form.pinned')}
        </label>
      </fieldset>

      {error ? <p className="lessons-error" role="alert">{error}</p> : null}

      <div className="lesson-form__actions">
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
