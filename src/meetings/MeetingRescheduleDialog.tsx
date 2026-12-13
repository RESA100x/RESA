import { useId, useState, type RefObject } from 'react';
import { Dialog } from '../components/Dialog';
import { DatePicker } from '../components/DatePicker';
import { TimePicker } from '../components/TimePicker';
import { t } from '../i18n';
import { draftOf, meetingWhen, validateMeetingDraft, type Meeting } from './meeting-model';
import { useMeetings } from './useMeetings';
import './meeting.css';

type MeetingRescheduleDialogProps = {
  meeting: Meeting;
  restoreFocusRef?: RefObject<HTMLElement | null>;
  onClose(): void;
};

function minutesOf(time: string): number {
  const [hour, minute] = time.split(':').map(Number);
  return (hour || 0) * 60 + (minute || 0);
}

function timeOf(total: number): string {
  const clamped = Math.max(0, Math.min(23 * 60 + 59, total));
  return `${String(Math.floor(clamped / 60)).padStart(2, '0')}:${String(clamped % 60).padStart(2, '0')}`;
}

/**
 * Moves one meeting without touching anything else: the calendar event follows
 * the new slot, the series rule stays as it was, and the reason is kept on the
 * meeting so a later reader knows why the slot changed.
 */
export function MeetingRescheduleDialog({ meeting, restoreFocusRef, onClose }: MeetingRescheduleDialogProps) {
  const titleId = useId();
  const { saveMeeting } = useMeetings();
  const [date, setDate] = useState(meeting.startsAt.slice(0, 10));
  const [start, setStart] = useState(meeting.startsAt.slice(11, 16));
  const [end, setEnd] = useState(meeting.endsAt.slice(11, 16));
  const [note, setNote] = useState(meeting.rescheduleNote);
  const [dateOpen, setDateOpen] = useState(false);
  const [startOpen, setStartOpen] = useState(false);
  const [endOpen, setEndOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [errorNote, setErrorNote] = useState('');

  function changeStart(value: string) {
    const duration = Math.max(0, minutesOf(end) - minutesOf(start));
    setStart(value);
    setEnd(timeOf(minutesOf(value) + duration));
  }

  async function save() {
    const draft = draftOf(meeting);
    draft.startsAt = `${date}T${start}`;
    draft.endsAt = `${date}T${end}`;
    draft.rescheduleNote = note.trim();
    const invalid = validateMeetingDraft(draft);
    if (invalid) {
      setErrorNote(invalid.message);
      return;
    }
    setBusy(true);
    setErrorNote('');
    try {
      await saveMeeting(meeting.id, draft);
      onClose();
    } catch (reason) {
      setErrorNote(
        typeof reason === 'object' && reason !== null && 'message' in reason && typeof reason.message === 'string'
          ? reason.message
          : t('common.opFailed')
      );
      setBusy(false);
    }
  }

  return (
    <Dialog
      title={t('meeting.rescheduleTitle')}
      ariaLabelledBy={titleId}
      isTopLayer={false}
      restoreFocusRef={restoreFocusRef}
      onRequestClose={onClose}
      className="meeting-reschedule-dialog"
      footer={
        <div className="meeting-dialog__footer">
          <span className="meeting-dialog__notes">
            {errorNote ? <span className="dialog-error" role="alert">{errorNote}</span> : null}
          </span>
          <button type="button" className="btn" onClick={onClose}>{t('common.cancel')}</button>
          <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void save()}>
            {busy ? t('common.saving') : t('meeting.rescheduleSave')}
          </button>
        </div>
      }
    >
      <div className="meeting-form">
        <p className="meeting-reschedule__current">
          {t('meeting.rescheduleCurrent', { when: meetingWhen(meeting, 'long') })}
        </p>
        <div className="meeting-form__row">
          <DatePicker
            id="meeting-reschedule-date"
            label={t('meeting.newDate')}
            value={date}
            disabled={busy}
            open={dateOpen}
            onOpenChange={setDateOpen}
            onChange={setDate}
          />
          <TimePicker
            id="meeting-reschedule-start"
            label={t('meeting.start')}
            value={start}
            disabled={busy}
            open={startOpen}
            onOpenChange={setStartOpen}
            onChange={changeStart}
          />
          <TimePicker
            id="meeting-reschedule-end"
            label={t('meeting.end')}
            value={end}
            disabled={busy}
            open={endOpen}
            onOpenChange={setEndOpen}
            onChange={setEnd}
          />
        </div>
        <label className="good-field">
          <span>{t('meeting.rescheduleNote')}</span>
          <input
            className="good-input"
            value={note}
            placeholder={t('meeting.rescheduleNotePlaceholder')}
            disabled={busy}
            onChange={(event) => setNote(event.target.value)}
          />
        </label>
        {meeting.seriesId ? <p className="meeting-reschedule__hint">{t('meeting.rescheduleSeriesHint')}</p> : null}
      </div>
    </Dialog>
  );
}