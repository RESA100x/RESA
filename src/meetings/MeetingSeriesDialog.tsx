import { Plus, Trash2, X } from '../components/icons';
import { useEffect, useId, useMemo, useState, type RefObject } from 'react';
import { Dialog } from '../components/Dialog';
import { DatePicker } from '../components/DatePicker';
import { Select } from '../components/Select';
import { TimePicker } from '../components/TimePicker';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { useContacts } from '../phonebook/useContacts';
import { useProjects } from '../projects/useProjects';
import { t } from '../i18n';
import {
  SERIES_CADENCES,
  WEEKDAYS,
  cadenceLabel,
  emptySeriesDraft,
  seriesDraftOf,
  validateSeriesDraft,
  weekdayLabel,
  type MeetingSeries,
  type MeetingSeriesDraft,
  type SeriesCadence
} from './meeting-model';
import { useMeetings } from './useMeetings';
import './meeting.css';

type MeetingSeriesDialogProps = {
  /** null opens the create form. */
  seriesId: string | null;
  restoreFocusRef?: RefObject<HTMLElement | null>;
  onClose(): void;
};

function message(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('common.opFailed');
}

export function MeetingSeriesDialog({ seriesId, restoreFocusRef, onClose }: MeetingSeriesDialogProps) {
  const titleId = useId();
  const { series, saveSeries, deleteSeries, generateOccurrences } = useMeetings();
  const { contacts } = useContacts();
  const { projects } = useProjects();
  const existing: MeetingSeries | null = seriesId ? series.data.find((row) => row.id === seriesId) ?? null : null;
  const [form, setForm] = useState<MeetingSeriesDraft>(() => (existing ? seriesDraftOf(existing) : emptySeriesDraft()));
  const [initialized, setInitialized] = useState(!seriesId);
  const [busy, setBusy] = useState(false);
  const [errorNote, setErrorNote] = useState('');
  const [statusNote, setStatusNote] = useState('');
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [dateOpen, setDateOpen] = useState(false);
  const [untilOpen, setUntilOpen] = useState(false);
  const [startOpen, setStartOpen] = useState(false);
  const [endOpen, setEndOpen] = useState(false);

  // The series list arrives asynchronously; seed the form once it resolves.
  // Without this the editor opened before the list loaded showed an empty
  // draft even though the series already had a time, secretary and members.
  useEffect(() => {
    if (seriesId && !initialized && existing) {
      setForm(seriesDraftOf(existing));
      setInitialized(true);
    }
  }, [existing, initialized, seriesId]);
  const contactOptions = useMemo(
    () => contacts.data.map((contact) => ({ value: contact.id, label: contact.name })),
    [contacts.data]
  );
  const projectOptions = useMemo(
    () => [
      { value: '', label: t('meeting.noProject') },
      ...projects.data.filter((project) => !project.archivedAt).map((project) => ({ value: project.id, label: project.name }))
    ],
    [projects.data]
  );
  const weekdayOptions = WEEKDAYS.map((day) => ({ value: String(day), label: weekdayLabel(day) }));
  const cadenceOptions = SERIES_CADENCES.map((cadence) => ({ value: cadence, label: cadenceLabel(cadence) }));

  function update<K extends keyof MeetingSeriesDraft>(key: K, value: MeetingSeriesDraft[K]) {
    setForm((current) => ({ ...current, [key]: value }));
  }

  function addAttendee(contactId: string) {
    if (!contactId) return;
    setForm((current) => current.attendees.some((attendee) => attendee.contactId === contactId)
      ? current
      : { ...current, attendees: [...current.attendees, { contactId, required: true }] });
  }

  function addAgendaItem() {
    setForm((current) => ({ ...current, agendaItems: [...current.agendaItems, ''] }));
  }

  function updateAgendaItem(index: number, value: string) {
    setForm((current) => ({
      ...current,
      agendaItems: current.agendaItems.map((item, position) => (position === index ? value : item))
    }));
  }

  function removeAgendaItem(index: number) {
    setForm((current) => ({
      ...current,
      agendaItems: current.agendaItems.filter((_, position) => position !== index)
    }));
  }

  async function runSave(): Promise<boolean> {
    const invalid = validateSeriesDraft(form);
    if (invalid) {
      setErrorNote(invalid.message);
      return false;
    }
    setBusy(true);
    setErrorNote('');
    setStatusNote('');
    try {
      await saveSeries(seriesId, form);
      setStatusNote(t('meeting.seriesSaved'));
      return true;
    } catch (reason) {
      setErrorNote(message(reason));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function runGenerate() {
    if (!seriesId) return;
    setBusy(true);
    try {
      const created = await generateOccurrences(seriesId, null);
      setStatusNote(t('meeting.seriesGenerated', { count: String(created) }));
    } catch (reason) {
      setErrorNote(message(reason));
    } finally {
      setBusy(false);
    }
  }

  async function runDelete() {
    if (!seriesId) return;
    setBusy(true);
    try {
      await deleteSeries(seriesId);
      setConfirmDelete(false);
      onClose();
    } catch (reason) {
      setErrorNote(message(reason));
      setBusy(false);
    }
  }

  return (
    <>
      <Dialog
        title={seriesId ? t('meeting.seriesEdit') : t('meeting.seriesCreate')}
        ariaLabelledBy={titleId}
        restoreFocusRef={restoreFocusRef}
        onRequestClose={onClose}
        className="meeting-dialog meeting-series-dialog"
        headerActions={
          <button type="button" className="good-icon-button" aria-label={t('common.close')} title={t('common.close')} onClick={onClose}>
            <X aria-hidden="true" />
          </button>
        }
        footer={
          <div className="meeting-dialog__footer">
            {seriesId ? (
              <button type="button" className="btn btn-sm btn-danger" disabled={busy} onClick={() => setConfirmDelete(true)}>
                <Trash2 aria-hidden="true" />
                {t('common.delete')}
              </button>
            ) : <span />}
            <span className="meeting-dialog__notes">
              {statusNote ? <span role="status">{statusNote}</span> : null}
              {errorNote ? <span className="dialog-error" role="alert">{errorNote}</span> : null}
            </span>
            {seriesId ? (
              <button type="button" className="btn btn-sm" disabled={busy} onClick={() => void runGenerate()}>
                {t('meeting.seriesGenerate')}
              </button>
            ) : null}
            <button type="button" className="btn" onClick={onClose}>{t('common.cancel')}</button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={busy || (Boolean(seriesId) && !initialized)}
              onClick={() => void runSave().then((saved) => { if (saved) onClose(); })}
            >
              {busy ? t('common.saving') : t('common.save')}
            </button>
          </div>
        }
      >
        {seriesId && !initialized ? (
          <p className="empty-copy" role="status">{t('meeting.loading')}</p>
        ) : (
        <div className="meeting-form">
          <div className="meeting-form__row">
            <label className="good-field meeting-form__title">
              <span>{t('meeting.title')}</span>
              <input className="good-input" value={form.title} disabled={busy} onChange={(event) => update('title', event.target.value)} />
            </label>
            <label className="good-field">
              <span>{t('meeting.unit')}</span>
              <input className="good-input" value={form.unit} disabled={busy} onChange={(event) => update('unit', event.target.value)} />
            </label>
            <Select
              id="series-project"
              label={t('meeting.project')}
              options={projectOptions}
              value={form.projectId ?? ''}
              disabled={busy}
              onChange={(value) => update('projectId', value || null)}
            />
          </div>

          <div className="meeting-form__row">
            <Select
              id="series-weekday"
              label={t('meeting.weekday')}
              options={weekdayOptions}
              value={String(form.weekday)}
              disabled={busy}
              onChange={(value) => update('weekday', Number(value))}
            />
            <Select
              id="series-cadence"
              label={t('meeting.cadence')}
              options={cadenceOptions}
              value={form.cadence}
              disabled={busy}
              onChange={(value) => update('cadence', value as SeriesCadence)}
            />
            <TimePicker
              id="series-start"
              label={t('meeting.start')}
              value={form.startTime}
              disabled={busy}
              open={startOpen}
              onOpenChange={setStartOpen}
              onChange={(value) => update('startTime', value)}
            />
            <TimePicker
              id="series-end"
              label={t('meeting.end')}
              value={form.endTime}
              disabled={busy}
              open={endOpen}
              onOpenChange={setEndOpen}
              onChange={(value) => update('endTime', value)}
            />
            <DatePicker
              id="series-anchor"
              label={t('meeting.seriesAnchor')}
              value={form.anchorDate}
              disabled={busy}
              open={dateOpen}
              onOpenChange={setDateOpen}
              onChange={(value) => update('anchorDate', value)}
            />
            <DatePicker
              id="series-until"
              label={t('meeting.seriesUntilLabel')}
              value={form.untilDate ?? ''}
              disabled={busy}
              open={untilOpen}
              onOpenChange={setUntilOpen}
              onChange={(value) => update('untilDate', value || null)}
            />
          </div>
          <p className="meeting-suggest__hint">{t('meeting.seriesUntilHint')}</p>

          <div className="meeting-form__row">
            <label className="good-field meeting-form__location">
              <span>{t('meeting.location')}</span>
              <input className="good-input" value={form.location} disabled={busy} onChange={(event) => update('location', event.target.value)} />
            </label>
            <label className="meeting-attendee__required">
              <input
                type="checkbox"
                className="form-check-input"
                checked={form.active}
                disabled={busy}
                onChange={(event) => update('active', event.target.checked)}
              />
              {t('meeting.seriesActive')}
            </label>
          </div>

          <section className="meeting-section">
            <h4>{t('meeting.seriesAgenda')}</h4>
            <p className="meeting-suggest__hint">{t('meeting.seriesAgendaHint')}</p>
            <div className="meeting-items">
              {form.agendaItems.map((item, index) => (
                <div key={index} className="meeting-item">
                  <input
                    className="good-input"
                    value={item}
                    placeholder={t('meeting.itemPlaceholder')}
                    aria-label={t('meeting.itemTitle')}
                    disabled={busy}
                    onChange={(event) => updateAgendaItem(index, event.target.value)}
                  />
                  <button
                    type="button"
                    className="btn btn-icon"
                    aria-label={t('meeting.removeItem')}
                    disabled={busy}
                    onClick={() => removeAgendaItem(index)}
                  >
                    <X aria-hidden="true" />
                  </button>
                </div>
              ))}
              <button type="button" className="btn btn-sm meeting-items__add" disabled={busy} onClick={addAgendaItem}>
                <Plus aria-hidden="true" />
                {t('meeting.addItem')}
              </button>
            </div>
          </section>

          <section className="meeting-section">
            <h4>{t('meeting.secretary')}</h4>
            <div className="meeting-form__row">
              <Select
                id="series-secretary"
                label={t('meeting.secretaryContact')}
                searchable
                options={[{ value: '', label: t('meeting.noSecretary') }, ...contactOptions]}
                value={form.secretaryContactId ?? ''}
                disabled={busy}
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
                <input className="good-input" value={form.secretaryName} disabled={busy} onChange={(event) => update('secretaryName', event.target.value)} />
              </label>
              <label className="good-field">
                <span>{t('meeting.secretaryRole')}</span>
                <input className="good-input" value={form.secretaryRole} disabled={busy} onChange={(event) => update('secretaryRole', event.target.value)} />
              </label>
              <label className="good-field">
                <span>{t('meeting.secretaryPhone')}</span>
                <input className="good-input" value={form.secretaryPhone} disabled={busy} onChange={(event) => update('secretaryPhone', event.target.value)} />
              </label>
            </div>
          </section>

          <section className="meeting-section">
            <h4>{t('meeting.attendees')}</h4>
            <div className="meeting-attendees">
              {form.attendees.length === 0 ? <p className="empty-copy">{t('meeting.noAttendees')}</p> : null}
              {form.attendees.map((attendee) => (
                <div key={attendee.contactId} className="meeting-attendee">
                  <span className="meeting-attendee__name">
                    {contacts.data.find((contact) => contact.id === attendee.contactId)?.name ?? attendee.contactId}
                  </span>
                  <label className="meeting-attendee__required">
                    <input
                      type="checkbox"
                      className="form-check-input"
                      checked={attendee.required}
                      disabled={busy}
                      onChange={(event) => setForm((current) => ({
                        ...current,
                        attendees: current.attendees.map((row) =>
                          row.contactId === attendee.contactId ? { ...row, required: event.target.checked } : row
                        )
                      }))}
                    />
                    {t('meeting.required')}
                  </label>
                  <button
                    type="button"
                    className="btn btn-icon"
                    aria-label={t('meeting.removeAttendee')}
                    disabled={busy}
                    onClick={() => setForm((current) => ({
                      ...current,
                      attendees: current.attendees.filter((row) => row.contactId !== attendee.contactId)
                    }))}
                  >
                    <X aria-hidden="true" />
                  </button>
                </div>
              ))}
            </div>
            <div className="meeting-attendees__add">
              <Select
                id="series-add-attendee"
                label={t('meeting.addAttendee')}
                hideLabel
                searchable
                options={[{ value: '', label: t('meeting.addAttendee') }, ...contactOptions]}
                value=""
                disabled={busy || contacts.data.length === 0}
                onChange={addAttendee}
              />
              {contacts.data.length === 0 ? <span className="empty-copy">{t('meeting.noContacts')}</span> : null}
            </div>
          </section>
        </div>
        )}
      </Dialog>

      {confirmDelete ? (
        <ConfirmDialog
          title={t('meeting.seriesDeleteTitle')}
          description={t('meeting.seriesDeleteBody', { title: form.title })}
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
