import { ArrowRightUp, Download, FileText, Paperclip, Plus, Sparkles, Trash2, X } from '../components/icons';
import { Fragment, useEffect, useId, useMemo, useRef, useState, type RefObject } from 'react';
import { save } from '@tauri-apps/plugin-dialog';
import { Dialog } from '../components/Dialog';
import { DatePicker } from '../components/DatePicker';
import { Select } from '../components/Select';
import { TimePicker } from '../components/TimePicker';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { formatIsoDisplay } from '../lib/calendar-system';
import { useContacts } from '../phonebook/useContacts';
import { useProjects } from '../projects/useProjects';
import { useTaskWorkspace } from '../tasks/TaskWorkspaceContext';
import { defaultTaskPriority } from '../tasks/task-model';
import { EntityAttachments } from '../workspace/EntityAttachments';
import { EntityLinks } from '../workspace/EntityLinks';
import { formatNumber, t } from '../i18n';
import {
  ACTION_STATUSES,
  AGENDA_STATUSES,
  ATTENDANCE_STATES,
  MEETING_STATUSES,
  actionStatusLabel,
  agendaStatusLabel,
  attendanceLabel,
  draftOf,
  emptyMeetingDraft,
  localStamp,
  meetingStatusLabel,
  validateMeetingDraft,
  type AttendanceState,
  type ActionStatus,
  type AgendaStatus,
  type AgendaSuggestion,
  type Meeting,
  type MeetingDraft,
  type MeetingItemDraft,
  type MeetingItemKind,
  type MeetingStatus
} from './meeting-model';
import { useMeetings } from './useMeetings';
import './meeting.css';

type MeetingDialogProps = {
  /** null opens the create form. */
  meetingId: string | null;
  restoreFocusRef?: RefObject<HTMLElement | null>;
  onClose(): void;
};

function message(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('common.opFailed');
}

function timeOf(stamp: string): string {
  return stamp.slice(11, 16);
}

function dateOf(stamp: string): string {
  return stamp.slice(0, 10);
}

function withDate(stamp: string, date: string): string {
  return `${date}T${timeOf(stamp) || '09:00'}`;
}

function withTime(stamp: string, time: string): string {
  return `${dateOf(stamp)}T${time}`;
}

/** One hour after a 'YYYY-MM-DDTHH:MM' stamp, clamped inside the same day. */
function hourLater(stamp: string): string {
  const [date, time] = stamp.split('T');
  const [hour, minute] = time.split(':').map(Number);
  if (hour >= 23) return `${date}T23:59`;
  return `${date}T${String(hour + 1).padStart(2, '0')}:${String(minute).padStart(2, '0')}`;
}

export function MeetingDialog({ meetingId, restoreFocusRef, onClose }: MeetingDialogProps) {
  const titleId = useId();
  const { meetings, saveMeeting, deleteMeeting, exportMeeting, exportMinutesForm, canExport, canTransfer, suggestAgenda, promoteToNextAgenda } = useMeetings();
  const { contacts } = useContacts();
  const { projects } = useProjects();
  const workspace = useTaskWorkspace();
  const meeting = meetingId ? meetings.data.find((row) => row.id === meetingId) ?? null : null;
  const [form, setForm] = useState<MeetingDraft>(() => (meeting ? draftOf(meeting) : emptyMeetingDraft()));
  const [initialized, setInitialized] = useState(!meetingId);
  // An existing meeting opens as a read-only sheet; editing is an explicit step
  // so a glance at the minutes can never rewrite them by accident.
  const [editing, setEditing] = useState(!meetingId);
  const [busy, setBusy] = useState(false);
  const [errorNote, setErrorNote] = useState('');
  const [statusNote, setStatusNote] = useState('');
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [dateOpen, setDateOpen] = useState(false);
  const [startOpen, setStartOpen] = useState(false);
  const [endOpen, setEndOpen] = useState(false);
  const [openItemDate, setOpenItemDate] = useState<string | null>(null);
  const [convertIndex, setConvertIndex] = useState<number | null>(null);
  const [attachIndex, setAttachIndex] = useState<number | null>(null);
  const [suggestions, setSuggestions] = useState<AgendaSuggestion[]>([]);
  const titleRef = useRef<HTMLInputElement>(null);
  const readOnly = !editing;
  const locked = busy || readOnly;

  // What is still owed from earlier meetings of this series, offered as the
  // starting agenda. Re-read when the meeting (and so its series) resolves.
  useEffect(() => {
    let cancelled = false;
    void suggestAgenda(meeting?.seriesId ?? null, meetingId)
      .then((rows) => { if (!cancelled) setSuggestions(rows); })
      .catch(() => { if (!cancelled) setSuggestions([]); });
    return () => { cancelled = true; };
  }, [meetingId, meeting?.seriesId, suggestAgenda]);

  // The list arrives asynchronously; seed the form once, never on every refresh.
  useEffect(() => {
    if (meetingId && !initialized && meeting) {
      setForm(draftOf(meeting));
      setInitialized(true);
    }
  }, [initialized, meeting, meetingId]);

  const contactOptions = useMemo(
    () => contacts.data.map((contact) => ({ value: contact.id, label: contact.name })),
    [contacts.data]
  );
  const contactName = (id: string | null) =>
    id ? contacts.data.find((contact) => contact.id === id)?.name ?? t('meeting.unknownContact') : '';
  const projectOptions = useMemo(
    () => [
      { value: '', label: t('meeting.noProject') },
      ...projects.data.filter((project) => !project.archivedAt).map((project) => ({ value: project.id, label: project.name }))
    ],
    [projects.data]
  );
  const statusOptions = MEETING_STATUSES.map((status) => ({ value: status, label: meetingStatusLabel(status) }));
  const attendanceOptions = ATTENDANCE_STATES.map((state) => ({ value: state, label: attendanceLabel(state) }));
  const actionOptions = ACTION_STATUSES.map((status) => ({ value: status, label: actionStatusLabel(status) }));
  const agendaOptions = AGENDA_STATUSES.map((status) => ({ value: status, label: agendaStatusLabel(status) }));

  function update<K extends keyof MeetingDraft>(key: K, value: MeetingDraft[K]) {
    setForm((current) => ({ ...current, [key]: value }));
  }

  function updateItem(index: number, patch: Partial<MeetingItemDraft>) {
    setForm((current) => ({
      ...current,
      items: current.items.map((item, position) => (position === index ? { ...item, ...patch } : item))
    }));
  }

  function addItem(kind: MeetingItemKind) {
    setForm((current) => ({
      ...current,
      items: [
        ...current.items,
        {
          id: null,
          kind,
          title: '',
          ownerContactId: null,
          dueDate: null,
          taskId: null,
          status: 'open',
          progress: 0,
          closedAt: null,
          carriedFromMeetingId: null
        }
      ]
    }));
  }

  function addSuggestion(suggestion: AgendaSuggestion) {
    setForm((current) => ({
      ...current,
      items: [
        ...current.items,
        {
          id: null,
          kind: 'agenda',
          title: t('meeting.suggestItem', { title: suggestion.title }),
          ownerContactId: suggestion.ownerContactId,
          dueDate: suggestion.dueDate,
          taskId: null,
          status: 'open',
          progress: 0,
          closedAt: null,
          carriedFromMeetingId: null
        }
      ]
    }));
  }

  function removeItem(index: number) {
    setForm((current) => ({ ...current, items: current.items.filter((_, position) => position !== index) }));
  }

  /** A decided agenda item becomes a follow-up with the same owner and due date. */
  function addDecision(index: number) {
    const source = form.items[index];
    if (!source || !source.title.trim()) return;
    setForm((current) => current.items.some(
      (item) => item.kind === 'followup' && item.title.trim() === source.title.trim()
    )
      ? current
      : {
          ...current,
          items: [
            ...current.items,
            {
              id: null,
              kind: 'followup',
              title: source.title,
              ownerContactId: source.ownerContactId,
              dueDate: source.dueDate,
              taskId: null,
              status: 'open',
              progress: 0,
              closedAt: null,
              carriedFromMeetingId: null
            }
          ]
        });
  }

  function addAttendee(contactId: string) {
    if (!contactId) return;
    setForm((current) => current.attendees.some((attendee) => attendee.contactId === contactId)
      ? current
      : {
          ...current,
          attendees: [...current.attendees, { contactId, required: true, attendance: 'unknown', lateMinutes: 0 }]
        });
  }

  function updateAttendee(contactId: string, patch: Partial<MeetingDraft['attendees'][number]>) {
    setForm((current) => ({
      ...current,
      attendees: current.attendees.map((attendee) =>
        attendee.contactId === contactId ? { ...attendee, ...patch } : attendee
      )
    }));
  }

  function removeAttendee(contactId: string) {
    setForm((current) => ({
      ...current,
      attendees: current.attendees.filter((attendee) => attendee.contactId !== contactId)
    }));
  }

  async function runSave(): Promise<boolean> {
    const invalid = validateMeetingDraft(form);
    if (invalid) {
      setErrorNote(invalid.message);
      return false;
    }
    setBusy(true);
    setErrorNote('');
    setStatusNote('');
    try {
      await saveMeeting(meetingId, form);
      setStatusNote(t('meeting.saved'));
      return true;
    } catch (reason) {
      setErrorNote(message(reason));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function runExport() {
    if (!meetingId) return;
    const path = await save({
      defaultPath: `${form.title.trim() || 'meeting'}.md`,
      filters: [{ name: t('meeting.exportFilter'), extensions: ['md'] }]
    }).catch(() => null);
    if (!path) return;
    try {
      const summary = await exportMeeting(meetingId, path);
      setStatusNote(t('meeting.exported', { path: summary.path }));
    } catch (reason) {
      setErrorNote(message(reason));
    }
  }

  async function runTemplate() {
    if (!meetingId) return;
    const path = await save({
      defaultPath: `${form.title.trim() || 'meeting'}-minutes.html`,
      filters: [{ name: t('meeting.templateFilter'), extensions: ['html'] }]
    }).catch(() => null);
    if (!path) return;
    try {
      const summary = await exportMinutesForm([meetingId], path);
      setStatusNote(t('meeting.templateExported', { path: summary.path }));
    } catch (reason) {
      setErrorNote(message(reason));
    }
  }

  async function runDelete() {
    if (!meetingId) return;
    setBusy(true);
    try {
      await deleteMeeting(meetingId);
      setConfirmDelete(false);
      onClose();
    } catch (reason) {
      setErrorNote(message(reason));
      setBusy(false);
    }
  }

  async function runPromote(itemId: string) {
    setBusy(true);
    setErrorNote('');
    setStatusNote('');
    try {
      await promoteToNextAgenda(itemId);
      setStatusNote(t('meeting.promotedToNext'));
    } catch (reason) {
      setErrorNote(message(reason) || t('meeting.promoteFailed'));
    } finally {
      setBusy(false);
    }
  }

  function carriedTitle(sourceId: string | null): string {
    if (!sourceId) return '';
    const source = meetings.data.find((row) => row.id === sourceId);
    return source ? t('meeting.carriedFromTitle', { title: source.title }) : t('meeting.carriedFrom');
  }

  const agendaItems = form.items.map((item, index) => ({ item, index })).filter(({ item }) => item.kind === 'agenda');
  const followups = form.items.map((item, index) => ({ item, index })).filter(({ item }) => item.kind === 'followup');
  const pendingSuggestions = suggestions.filter((suggestion) =>
    !form.items.some((item) => item.title.trim() === t('meeting.suggestItem', { title: suggestion.title }).trim())
  );

  function renderItems(kind: MeetingItemKind, rows: { item: MeetingItemDraft; index: number }[]) {
    return (
      <div className="meeting-items">
        {rows.map(({ item, index }) => (
          <Fragment key={`${kind}-${index}`}>
          <div className="meeting-item">
            <input
              className="good-input"
              value={item.title}
              placeholder={t(kind === 'agenda' ? 'meeting.itemPlaceholder' : 'meeting.followupPlaceholder')}
              aria-label={t('meeting.itemTitle')}
              disabled={locked}
              onChange={(event) => updateItem(index, { title: event.target.value })}
            />
            {kind === 'agenda' && item.carriedFromMeetingId ? (
              <span
                className="meeting-item__carried"
                title={carriedTitle(item.carriedFromMeetingId)}
              >
                {t('meeting.carriedFrom')}
              </span>
            ) : null}
            <Select
              id={`meeting-item-owner-${index}`}
              label={t('meeting.owner')}
              hideLabel
              searchable
              large
              options={[{ value: '', label: t('meeting.noOwner') }, ...contactOptions]}
              value={item.ownerContactId ?? ''}
              disabled={locked}
              onChange={(value) => updateItem(index, { ownerContactId: value || null })}
            />
            <DatePicker
              id={`meeting-item-due-${index}`}
              label={t('meeting.dueDate')}
              hideLabel
              value={item.dueDate ?? ''}
              disabled={locked}
              open={openItemDate === `${kind}-${index}`}
              onOpenChange={(open) => setOpenItemDate(open ? `${kind}-${index}` : null)}
              onChange={(value) => updateItem(index, { dueDate: value || null })}
            />
            {kind === 'agenda' ? (
              <Select
                id={`meeting-item-agenda-status-${index}`}
                label={t('meeting.agendaOutcome')}
                hideLabel
                options={agendaOptions}
                value={item.status}
                disabled={locked}
                onChange={(value) => updateItem(index, { status: value as AgendaStatus })}
              />
            ) : null}
            {kind === 'followup' ? (
              <Select
                id={`meeting-item-status-${index}`}
                label={t('meeting.actionStatus')}
                hideLabel
                options={actionOptions}
                value={item.status}
                disabled={locked}
                onChange={(value) => updateItem(index, {
                  status: value as ActionStatus,
                  progress: value === 'done' ? 100 : item.progress,
                  closedAt: value === 'done' ? (item.closedAt ?? new Date().toISOString()) : null
                })}
              />
            ) : null}
            {kind === 'agenda' && item.status === 'decided' && !readOnly ? (
              <button
                type="button"
                className="btn btn-sm"
                disabled={locked || !item.title.trim()}
                title={t('meeting.addDecisionHint')}
                onClick={() => addDecision(index)}
              >
                <Plus aria-hidden="true" />
                {t('meeting.addDecision')}
              </button>
            ) : null}
            {item.taskId ? (
              <span className="meeting-item__task" title={t('meeting.linkedTask')}>
                {t('meeting.linkedTask')}
              </span>
            ) : readOnly ? null : (
              <button
                type="button"
                className="btn btn-sm"
                disabled={locked || !item.title.trim()}
                onClick={() => setConvertIndex(index)}
              >
                {t('meeting.toTask')}
              </button>
            )}
            {kind === 'followup' ? (
              <button
                type="button"
                className="btn btn-icon"
                aria-label={t('meeting.attach')}
                title={item.id ? t('meeting.attach') : t('meeting.attachHint')}
                disabled={!item.id}
                onClick={() => setAttachIndex(attachIndex === index ? null : index)}
              >
                <Paperclip aria-hidden="true" />
              </button>
            ) : null}
            {kind === 'followup' && item.id && !readOnly ? (
              <button
                type="button"
                className="btn btn-icon"
                aria-label={t('meeting.promoteToNextAgenda')}
                disabled={busy}
                title={t('meeting.promoteToNextAgenda')}
                onClick={() => void runPromote(item.id as string)}
              >
                <ArrowRightUp aria-hidden="true" />
              </button>
            ) : null}
            {!readOnly ? (
              <button
                type="button"
                className="btn btn-icon"
                aria-label={t('meeting.removeItem')}
                title={t('common.delete')}
                disabled={locked}
                onClick={() => removeItem(index)}
              >
                <X aria-hidden="true" />
              </button>
            ) : null}
          </div>
          {kind === 'followup' && attachIndex === index ? (
            item.id ? (
              <div className="meeting-item__attachments">
                <EntityAttachments entityType="meeting_item" entityId={item.id} readOnly={locked} />
              </div>
            ) : (
              <p className="empty-copy meeting-item__attachments">{t('meeting.attachHint')}</p>
            )
          ) : null}
          </Fragment>
        ))}
        {readOnly ? null : (
          <button type="button" className="btn btn-sm meeting-items__add" disabled={locked} onClick={() => addItem(kind)}>
            <Plus aria-hidden="true" />
            {t(kind === 'agenda' ? 'meeting.addItem' : 'meeting.addFollowup')}
          </button>
        )}
      </div>
    );
  }

  const loading = Boolean(meetingId) && meetings.status === 'loading' && !initialized;
  const missingMeeting = Boolean(meetingId) && meetings.status === 'ready' && !meeting;

  return (
    <>
      <Dialog
        title={meetingId ? (editing ? t('meeting.editMode') : t('meeting.viewMode')) : t('meeting.createTitle')}
        ariaLabelledBy={titleId}
        initialFocusRef={titleRef}
        restoreFocusRef={restoreFocusRef}
        onRequestClose={onClose}
        className="meeting-dialog"
        headerActions={
          <>
            {canExport && meetingId ? (
              <button
                type="button"
                className="good-icon-button"
                aria-label={t('meeting.export')}
                title={t('meeting.export')}
                disabled={locked}
                onClick={() => void runExport()}
              >
                <Download aria-hidden="true" />
              </button>
            ) : null}
            {canTransfer && meetingId ? (
              <button
                type="button"
                className="good-icon-button"
                aria-label={t('meeting.templateExport')}
                title={t('meeting.templateExport')}
                disabled={locked}
                onClick={() => void runTemplate()}
              >
                <FileText aria-hidden="true" />
              </button>
            ) : null}
            <button
              type="button"
              className="good-icon-button"
              aria-label={t('common.close')}
              title={t('common.close')}
              onClick={onClose}
            >
              <X aria-hidden="true" />
            </button>
          </>
        }
        footer={
          <div className="meeting-dialog__footer">
            {meetingId && editing ? (
              <button type="button" className="btn btn-sm btn-danger" disabled={locked} onClick={() => setConfirmDelete(true)}>
                <Trash2 aria-hidden="true" />
                {t('common.delete')}
              </button>
            ) : <span />}
            <span className="meeting-dialog__notes">
              {statusNote ? <span role="status">{statusNote}</span> : null}
              {errorNote ? <span className="dialog-error" role="alert">{errorNote}</span> : null}
            </span>
            {meetingId && readOnly ? (
              <>
                <button type="button" className="btn" onClick={onClose}>{t('common.close')}</button>
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={loading || missingMeeting}
                  onClick={() => setEditing(true)}
                >
                  {t('meeting.edit')}
                </button>
              </>
            ) : (
              <>
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => {
                    if (meetingId && meeting) {
                      setForm(draftOf(meeting));
                      setEditing(false);
                    } else {
                      onClose();
                    }
                  }}
                >
                  {t('common.cancel')}
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={locked || loading || missingMeeting}
                  onClick={() => void runSave().then((saved) => { if (saved) onClose(); })}
                >
                  {busy ? t('common.saving') : t('common.save')}
                </button>
              </>
            )}
          </div>
        }
      >
        {loading ? <p className="empty-copy">{t('meeting.loading')}</p> : null}
        {missingMeeting ? <p className="empty-copy">{t('meeting.notFound')}</p> : null}
        {!loading && !missingMeeting ? (
          <div className="meeting-form">
            <div className="meeting-form__row">
              <label className="good-field meeting-form__title">
                <span>{t('meeting.title')}</span>
                <input
                  ref={titleRef}
                  className="good-input"
                  value={form.title}
                  disabled={locked}
                  onChange={(event) => update('title', event.target.value)}
                />
              </label>
              <Select
                id="meeting-status"
                label={t('meeting.status')}
                options={statusOptions}
                value={form.status}
                disabled={locked}
                onChange={(value) => update('status', value as MeetingStatus)}
              />
              <Select
                id="meeting-project"
                label={t('meeting.project')}
                options={projectOptions}
                value={form.projectId ?? ''}
                disabled={locked}
                onChange={(value) => update('projectId', value || null)}
              />
            </div>
            <div className="meeting-form__row">
              <DatePicker
                id="meeting-date"
                label={t('meeting.date')}
                value={dateOf(form.startsAt)}
                disabled={locked}
                open={dateOpen}
                onOpenChange={setDateOpen}
                onChange={(value) => setForm((current) => ({
                  ...current,
                  startsAt: withDate(current.startsAt, value),
                  endsAt: withDate(current.endsAt, value)
                }))}
              />
              <TimePicker
                id="meeting-start"
                label={t('meeting.start')}
                value={timeOf(form.startsAt)}
                disabled={locked}
                open={startOpen}
                onOpenChange={setStartOpen}
                onChange={(value) => setForm((current) => ({
                  ...current,
                  startsAt: withTime(current.startsAt, value),
                  endsAt: current.endsAt <= withTime(current.startsAt, value)
                    ? hourLater(withTime(current.startsAt, value))
                    : current.endsAt
                }))}
              />
              <TimePicker
                id="meeting-end"
                label={t('meeting.end')}
                value={timeOf(form.endsAt)}
                disabled={locked}
                open={endOpen}
                onOpenChange={setEndOpen}
                onChange={(value) => update('endsAt', withTime(form.endsAt, value))}
              />
              <label className="good-field meeting-form__location">
                <span>{t('meeting.location')}</span>
                <input
                  className="good-input"
                  value={form.location}
                  placeholder={t('meeting.locationPlaceholder')}
                  disabled={locked}
                  onChange={(event) => update('location', event.target.value)}
                />
              </label>
            </div>

            {form.status === 'held_late' ? (
              <label className="good-field">
                <span>{t('meeting.delayReason')}</span>
                <input
                  className="good-input"
                  value={form.rescheduleNote}
                  placeholder={t('meeting.delayReasonPlaceholder')}
                  disabled={locked}
                  onChange={(event) => update('rescheduleNote', event.target.value)}
                />
              </label>
            ) : null}

            <section className="meeting-section">
              <h4>{t('meeting.secretary')}</h4>
              <div className="meeting-form__row">
                <Select
                  id="meeting-secretary"
                  label={t('meeting.secretaryContact')}
                  searchable
                  options={[{ value: '', label: t('meeting.noSecretary') }, ...contactOptions]}
                  value={form.secretaryContactId ?? ''}
                  disabled={locked}
                  onChange={(value) => {
                    const contact = contacts.data.find((row) => row.id === value);
                    setForm((current) => ({
                      ...current,
                      secretaryContactId: value || null,
                      secretaryName: contact?.name ?? current.secretaryName,
                      secretaryPhone: contact?.phone ?? current.secretaryPhone
                    }));
                  }}
                />
                <label className="good-field">
                  <span>{t('meeting.secretaryName')}</span>
                  <input
                    className="good-input"
                    value={form.secretaryName}
                    disabled={locked}
                    onChange={(event) => update('secretaryName', event.target.value)}
                  />
                </label>
                <label className="good-field">
                  <span>{t('meeting.secretaryRole')}</span>
                  <input
                    className="good-input"
                    value={form.secretaryRole}
                    disabled={locked}
                    onChange={(event) => update('secretaryRole', event.target.value)}
                  />
                </label>
                <label className="good-field">
                  <span>{t('meeting.secretaryPhone')}</span>
                  <input
                    className="good-input"
                    value={form.secretaryPhone}
                    disabled={locked}
                    onChange={(event) => update('secretaryPhone', event.target.value)}
                  />
                </label>
              </div>
            </section>

            <section className="meeting-section">
              <h4>{t('meeting.attendees')}</h4>
              <div className="meeting-attendees">
                {form.attendees.length === 0 ? <p className="empty-copy">{t('meeting.noAttendees')}</p> : null}
                {form.attendees.map((attendee) => (
                  <div key={attendee.contactId} className="meeting-attendee">
                    <span className="meeting-attendee__name">{contactName(attendee.contactId)}</span>
                    <label className="meeting-attendee__required">
                      <input
                        type="checkbox"
                        className="form-check-input"
                        checked={attendee.required}
                        disabled={locked}
                        onChange={(event) => updateAttendee(attendee.contactId, { required: event.target.checked })}
                      />
                      {t('meeting.required')}
                    </label>
                    <Select
                      id={`meeting-attendance-${attendee.contactId}`}
                      label={t('meeting.attendance')}
                      hideLabel
                      options={attendanceOptions}
                      value={attendee.attendance}
                      disabled={locked}
                      onChange={(value) => updateAttendee(attendee.contactId, {
                        attendance: value as AttendanceState,
                        lateMinutes: value === 'late' ? attendee.lateMinutes || 5 : 0
                      })}
                    />
                    {attendee.attendance === 'late' ? (
                      <label className="meeting-attendee__late">
                        <input
                          type="number"
                          className="good-input"
                          min={0}
                          max={1440}
                          value={attendee.lateMinutes}
                          disabled={locked}
                          aria-label={t('meeting.lateMinutes')}
                          onChange={(event) => updateAttendee(attendee.contactId, {
                            lateMinutes: Math.max(0, Math.min(1440, Number(event.target.value) || 0))
                          })}
                        />
                        <span>{t('meeting.minutesUnit')}</span>
                      </label>
                    ) : null}
                    <button
                      type="button"
                      className="btn btn-icon"
                      aria-label={t('meeting.removeAttendee')}
                      title={t('common.delete')}
                      disabled={locked}
                      onClick={() => removeAttendee(attendee.contactId)}
                    >
                      <X aria-hidden="true" />
                    </button>
                  </div>
                ))}
              </div>
              <div className="meeting-attendees__add">
                <Select
                  id="meeting-add-attendee"
                  label={t('meeting.addAttendee')}
                  hideLabel
                  searchable
                  options={[{ value: '', label: t('meeting.addAttendee') }, ...contactOptions]}
                  value=""
                  disabled={locked || contacts.data.length === 0}
                  onChange={addAttendee}
                />
                {contacts.data.length === 0 ? <span className="empty-copy">{t('meeting.noContacts')}</span> : null}
              </div>
            </section>

            <section className="meeting-section">
              <h4>{t('meeting.agendaItems')}</h4>
              {pendingSuggestions.length > 0 ? (
                <div className="meeting-suggest">
                  <div className="meeting-suggest__head">
                    <Sparkles aria-hidden="true" />
                    <span>{t('meeting.suggestions')}</span>
                    <span className="meeting-suggest__count">{formatNumber(pendingSuggestions.length)}</span>
                  </div>
                  <p className="meeting-suggest__hint">{t('meeting.suggestHint')}</p>
                  <div className="meeting-suggest__list">
                    {pendingSuggestions.map((suggestion) => (
                      <div
                        key={`${suggestion.sourceMeetingId}:${suggestion.title}`}
                        className="meeting-suggest__item"
                        data-overdue={suggestion.overdue ? 'true' : 'false'}
                      >
                        <span className="meeting-suggest__title">{suggestion.title}</span>
                        <span className="meeting-suggest__meta">
                          <span>{t('meeting.suggestFrom', { title: suggestion.sourceMeetingTitle })}</span>
                          {suggestion.dueDate ? (
                            <span className={suggestion.overdue ? 'meeting-suggest__due meeting-suggest__due--late' : 'meeting-suggest__due'}>
                              {t('meeting.actionDue', { date: formatIsoDisplay(suggestion.dueDate) })}
                            </span>
                          ) : null}
                        </span>
                        <button
                          type="button"
                          className="btn btn-sm"
                          disabled={locked}
                          onClick={() => addSuggestion(suggestion)}
                        >
                          <Plus aria-hidden="true" />
                          {t('meeting.suggestAdd')}
                        </button>
                      </div>
                    ))}
                  </div>
                </div>
              ) : null}
              {renderItems('agenda', agendaItems)}
            </section>

            <section className="meeting-section">
              <h4>{t('meeting.followups')}</h4>
              {renderItems('followup', followups)}
            </section>

            <label className="good-field">
              <span>{t('meeting.minutes')}</span>
              <textarea
                className="good-input meeting-form__text"
                rows={4}
                value={form.minutes}
                placeholder={t('meeting.minutesPlaceholder')}
                disabled={locked}
                onChange={(event) => update('minutes', event.target.value)}
              />
            </label>
            {meetingId ? (
              <>
                <EntityAttachments entityType="meeting" entityId={meetingId} readOnly={locked} />
                <EntityLinks entityType="meeting" entityId={meetingId} readOnly={locked} />
              </>
            ) : null}
          </div>
        ) : null}
      </Dialog>

      {convertIndex !== null ? (
        <TaskFromItemDialog
          item={form.items[convertIndex]}
          meetingTitle={form.title}
          projectId={form.projectId}
          contacts={contactOptions}
          lanes={workspace.workspace.data.lanes.map((lane) => ({ value: lane.id, label: lane.name }))}
          projects={projectOptions}
          onClose={() => setConvertIndex(null)}
          onCreated={async (taskId, dueDate) => {
            const updated = form.items.map((item, index) =>
              index === convertIndex ? { ...item, taskId, dueDate: dueDate ?? item.dueDate } : item
            );
            const next = { ...form, items: updated };
            setForm(next);
            setConvertIndex(null);
            try {
              await saveMeeting(meetingId, next);
              setStatusNote(t('meeting.taskCreated'));
            } catch (reason) {
              setErrorNote(message(reason));
            }
          }}
        />
      ) : null}

      {confirmDelete ? (
        <ConfirmDialog
          title={t('meeting.deleteTitle')}
          description={t('meeting.deleteBody', { title: form.title })}
          tone="danger"
          confirmLabel={t('common.delete')}
          busyLabel={t('common.saving')}
          busy={busy}
          onConfirm={() => void runDelete()}
          onCancel={() => setConfirmDelete(false)}
        />
      ) : null}
    </>
  );
}

type TaskFromItemDialogProps = {
  item: MeetingItemDraft;
  meetingTitle: string;
  projectId: string | null;
  contacts: { value: string; label: string }[];
  lanes: { value: string; label: string }[];
  projects: { value: string; label: string }[];
  onClose(): void;
  onCreated(taskId: string, dueDate: string | null, laneId: string | null): Promise<void>;
};

/** Turns an agenda item or follow-up into a real task, with the board lane,
 *  project and person chosen up front so it lands where the follow-up belongs. */
function TaskFromItemDialog({
  item,
  meetingTitle,
  projectId,
  contacts,
  lanes,
  projects,
  onClose,
  onCreated
}: TaskFromItemDialogProps) {
  const workspace = useTaskWorkspace();
  const [title, setTitle] = useState(item.title);
  const [laneId, setLaneId] = useState('');
  const [project, setProject] = useState(projectId ?? '');
  const [assignee, setAssignee] = useState(item.ownerContactId ?? '');
  const [dueDate, setDueDate] = useState(item.dueDate ?? '');
  const [dateOpen, setDateOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [errorNote, setErrorNote] = useState('');
  const headingId = useId();

  async function create() {
    if (!title.trim()) {
      setErrorNote(t('meeting.errorItemTitle'));
      return;
    }
    setBusy(true);
    setErrorNote('');
    try {
      const task = await workspace.createTask({
        title: title.trim(),
        description: t('meeting.taskDescription', { meeting: meetingTitle }),
        priority: defaultTaskPriority,
        dueDate: dueDate || null,
        completed: false,
        laneId: laneId || null,
        tagIds: []
      });
      if (assignee) await workspace.setTaskAssignee(task.id, assignee);
      if (project) await workspace.setTaskProject(task.id, project);
      await onCreated(task.id, dueDate || null, laneId || null);
    } catch (reason) {
      setErrorNote(message(reason));
      setBusy(false);
    }
  }

  return (
    <Dialog
      title={t('meeting.taskDialogTitle')}
      ariaLabelledBy={headingId}
      isTopLayer={false}
      onRequestClose={onClose}
      className="meeting-task-dialog"
      footer={
        <div className="meeting-dialog__footer">
          <span className="meeting-dialog__notes">
            {errorNote ? <span className="dialog-error" role="alert">{errorNote}</span> : null}
          </span>
          <button type="button" className="btn" onClick={onClose}>{t('common.cancel')}</button>
          <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void create()}>
            {busy ? t('common.saving') : t('meeting.createTask')}
          </button>
        </div>
      }
    >
      <div className="meeting-form">
        <label className="good-field">
          <span>{t('meeting.taskTitle')}</span>
          <input className="good-input" value={title} disabled={busy} onChange={(event) => setTitle(event.target.value)} />
        </label>
        <div className="meeting-form__row">
          <Select
            id="meeting-task-lane"
            label={t('taskModal.lane')}
            options={[{ value: '', label: t('taskModal.noLane') }, ...lanes]}
            value={laneId}
            disabled={busy}
            onChange={setLaneId}
          />
          <Select
            id="meeting-task-project"
            label={t('taskModal.project')}
            options={projects}
            value={project}
            disabled={busy}
            onChange={setProject}
          />
          <Select
            id="meeting-task-assignee"
            label={t('meeting.assignee')}
            searchable
            options={[{ value: '', label: t('meeting.noOwner') }, ...contacts]}
            value={assignee}
            disabled={busy}
            onChange={setAssignee}
          />
          <DatePicker
            id="meeting-task-due"
            label={t('taskModal.dueDate')}
            value={dueDate}
            disabled={busy}
            open={dateOpen}
            onOpenChange={setDateOpen}
            onChange={setDueDate}
          />
        </div>
      </div>
    </Dialog>
  );
}

export type { Meeting };
