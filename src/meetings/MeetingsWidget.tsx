import {
  AlertTriangle,
  BarChart3,
  Bell,
  CalendarRange,
  Clock3,
  Download,
  FolderOpen,
  ListCheck,
  Plus,
  Repeat,
  Trash2,
  X
} from '../components/icons';
import { useMemo, useRef, useState } from 'react';
import { open as openDialog, save } from '@tauri-apps/plugin-dialog';
import { Dialog } from '../components/Dialog';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { DatePicker } from '../components/DatePicker';
import { formatNumber, t } from '../i18n';
import { useCurrentTime } from '../app/useCurrentTime';
import { formatIsoDisplay } from '../lib/calendar-system';
import { MeetingDialog } from './MeetingDialog';
import { MeetingRescheduleDialog } from './MeetingRescheduleDialog';
import { MeetingSeriesDialog } from './MeetingSeriesDialog';
import { useContacts } from '../phonebook/useContacts';
import { Select } from '../components/Select';
import {
  actionCounts,
  actionStatusLabel,
  attendanceCounts,
  cadenceLabel,
  collectActions,
  isActionOverdue,
  isUpcoming,
  localDate,
  meetingDate,
  meetingDay,
  meetingStatusLabel,
  meetingTimeRange,
  reportTotals,
  secretaryLabel,
  sortMeetings,
  weekdayLabel,
  type ActionStatus,
  type MeetingAction,
  type MeetingImportSummary
} from './meeting-model';
import { useMeetings } from './useMeetings';
import './meeting.css';

type Tab = 'meetings' | 'actions' | 'plan' | 'report';
type ActionFilter = 'open' | 'overdue' | 'all';
type ReportFilter = 'all' | 'held' | 'heldLate' | 'planned' | 'cancelled';

/**
 * The meetings block follows the phone book and the archive: one cell, one
 * glyph, a badge with the number of meetings still ahead. The working sheet
 * lives in the modal, with three views: the schedule, the open actions that
 * came out of past meetings, and the recurring weekly plan of the units.
 */
export function MeetingsWidget({ readOnly = false, mobile = false }: { readOnly?: boolean; mobile?: boolean }) {
  const {
    meetings,
    series,
    report,
    reload,
    seedPlan,
    exportActions,
    exportSchedule,
    exportReport,
    exportMinutesBlank,
    exportReportHtml,
    importMinutes,
    deleteMeetings,
    generateOccurrences,
    canTransfer,
    canBlankForm,
    canReportHtml,
    canManageSeries
  } = useMeetings();
  const now = useCurrentTime();
  const { contacts } = useContacts();
  const [open, setOpen] = useState(false);
  const [tab, setTab] = useState<Tab>('meetings');
  const [actionFilter, setActionFilter] = useState<ActionFilter>('open');
  const [reportFilter, setReportFilter] = useState<ReportFilter>('all');
  const [reportFrom, setReportFrom] = useState(() => localDate(new Date(Date.now() - 6 * 24 * 60 * 60 * 1000)));
  const [reportTo, setReportTo] = useState(() => localDate(new Date()));
  const [openReportPicker, setOpenReportPicker] = useState<'from' | 'to' | null>(null);
  const [reportBusy, setReportBusy] = useState(false);
  const [ownerFilter, setOwnerFilter] = useState('');
  const [editing, setEditing] = useState<{ id: string | null } | null>(null);
  const [editingSeries, setEditingSeries] = useState<{ id: string | null } | null>(null);
  const [rescheduling, setRescheduling] = useState<string | null>(null);
  const [selecting, setSelecting] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [confirmBulk, setConfirmBulk] = useState(false);
  const [bulkBusy, setBulkBusy] = useState(false);
  const [transferBusy, setTransferBusy] = useState<'template' | 'import' | null>(null);
  const [pendingImport, setPendingImport] = useState<{ path: string; summary: MeetingImportSummary } | null>(null);
  const [note, setNote] = useState('');
  const tileRef = useRef<HTMLButtonElement>(null);

  const rows = useMemo(() => sortMeetings(meetings.data, now), [meetings.data, now]);
  const upcoming = rows.filter((meeting) => isUpcoming(meeting, now));
  const soon = upcoming.filter((meeting) => {
    const start = meetingDate(meeting.startsAt);
    return start !== null && start.getTime() - now.getTime() <= 24 * 60 * 60 * 1000;
  });
  const soonIds = new Set(soon.map((meeting) => meeting.id));
  const later = upcoming.filter((meeting) => !soonIds.has(meeting.id));
  const past = rows.filter((meeting) => !isUpcoming(meeting, now));
  const actions = useMemo(() => collectActions(meetings.data, now), [meetings.data, now]);
  const counts = useMemo(() => actionCounts(meetings.data, now), [meetings.data, now]);
  const filteredReport = useMemo(() => {
    if (reportFilter === 'all') return report;
    if (reportFilter === 'held') return report.filter((row) => row.status === 'held');
    if (reportFilter === 'heldLate') return report.filter((row) => row.status === 'held_late');
    if (reportFilter === 'planned') return report.filter((row) => row.status === 'planned');
    return report.filter((row) => row.status === 'cancelled');
  }, [report, reportFilter]);
  const totals = useMemo(() => reportTotals(filteredReport), [filteredReport]);
  const contactName = (id: string | null) =>
    id ? contacts.data.find((contact) => contact.id === id)?.name ?? t('meeting.unknownContact') : '';
  const ownerOptions = useMemo(
    () => [{ value: '', label: t('meeting.allOwners') }, ...contacts.data.map((contact) => ({ value: contact.id, label: contact.name }))],
    [contacts.data]
  );
  const ready = meetings.status === 'ready';
  const failed = meetings.status === 'error';
  const next = upcoming[0] ?? null;

  const visibleActions = actions.filter((action) => {
    if (ownerFilter && action.item.ownerContactId !== ownerFilter) return false;
    if (actionFilter === 'all') return true;
    if (actionFilter === 'overdue') return isActionOverdue(action.item, now);
    return action.item.status === 'open' || action.item.status === 'in_progress';
  });

  const planByDay = useMemo(() => {
    const groups = new Map<number, typeof series.data>();
    for (const entry of series.data) {
      const list = groups.get(entry.weekday) ?? [];
      list.push(entry);
      groups.set(entry.weekday, list);
    }
    return [...groups.entries()]
      .sort((left, right) => left[0] - right[0])
      .map(([weekday, items]) => ({
        weekday,
        items: [...items].sort((left, right) => left.startTime.localeCompare(right.startTime))
      }));
  }, [series.data]);

  function renderRow(meeting: (typeof rows)[number]) {
    const going = attendanceCounts(meeting);
    const present = going.present + going.late;
    const secretary = secretaryLabel(meeting);
    const checked = selected.has(meeting.id);
    return (
      <div
        key={meeting.id}
        className="meeting-row"
        data-status={meeting.status}
        data-selected={checked ? 'true' : 'false'}
      >
        {selecting ? (
          <input
            type="checkbox"
            className="meeting-row__check form-check-input"
            checked={checked}
            aria-label={t('meeting.selectRow', { title: meeting.title })}
            onChange={() => toggleSelected(meeting.id)}
          />
        ) : null}
        <button
          type="button"
          className="meeting-row__open"
          onClick={() => (selecting ? toggleSelected(meeting.id) : setEditing({ id: meeting.id }))}
        >
          <span className="meeting-row__when">
            <span className="meeting-row__day">{meetingDay(meeting)}</span>
            <span className="meeting-row__time">{meetingTimeRange(meeting)}</span>
          </span>
          <span className="meeting-row__main">
            <span className="meeting-row__title">{meeting.title}</span>
            <span className="meeting-row__meta">
              {meeting.location ? <span>{meeting.location}</span> : null}
              {secretary ? <span>{t('meeting.secretaryShort', { name: secretary })}</span> : null}
              <span>{t('meeting.attendeeCount', { count: formatNumber(meeting.attendees.length) })}</span>
              {meeting.status === 'held' && meeting.attendees.length > 0
                ? <span>{t('meeting.presentCount', { count: formatNumber(present) })}</span>
                : null}
              {meeting.rescheduleNote ? (
                <span className="meeting-row__moved" title={meeting.rescheduleNote}>
                  {t('meeting.rescheduledBadge')}
                </span>
              ) : null}
            </span>
          </span>
          <span className="meeting-row__status">{meetingStatusLabel(meeting.status)}</span>
        </button>
        {selecting ? null : (
          <button
            type="button"
            className="good-icon-button meeting-row__reschedule"
            aria-label={t('meeting.reschedule')}
            title={t('meeting.reschedule')}
            onClick={() => setRescheduling(meeting.id)}
          >
            <Clock3 aria-hidden="true" />
          </button>
        )}
      </div>
    );
  }

  function toggleSelected(id: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function exitSelection() {
    setSelecting(false);
    setSelected(new Set());
  }

  async function runBulkDelete() {
    setBulkBusy(true);
    try {
      const removed = await deleteMeetings([...selected]);
      setNote(t('meeting.deletedMany', { count: formatNumber(removed) }));
      setConfirmBulk(false);
      exitSelection();
    } catch {
      setNote(t('common.opFailed'));
      setBulkBusy(false);
    }
  }

  function renderAction(action: MeetingAction) {
    const overdue = isActionOverdue(action.item, now);
    return (
      <button
        key={`${action.meeting.id}:${action.item.id}`}
        type="button"
        className="meeting-action"
        data-status={action.item.status}
        data-overdue={overdue ? 'true' : 'false'}
        onClick={() => setEditing({ id: action.meeting.id })}
      >
        <span className="meeting-action__head">
          <span className="meeting-action__title">{action.item.title}</span>
          <span className="meeting-action__status" data-status={action.item.status}>
            {actionStatusLabel(action.item.status as ActionStatus)}
          </span>
        </span>
        <span className="meeting-action__meta">
          <span>{action.meeting.title}</span>
          {action.item.ownerContactId ? (
            <span>{t('meeting.actionOwner', { name: contactName(action.item.ownerContactId) })}</span>
          ) : null}
          {action.item.dueDate ? (
            <span className={overdue ? 'meeting-action__due meeting-action__due--late' : 'meeting-action__due'}>
              {t('meeting.actionDue', { date: formatIsoDisplay(action.item.dueDate) })}
            </span>
          ) : null}
          {overdue ? <span className="meeting-action__late">{t('meeting.actionOverdue')}</span> : null}
        </span>
        <span className="meeting-action__bar" aria-hidden="true">
          <span style={{ width: `${action.item.progress}%` }} />
        </span>
      </button>
    );
  }

  async function runExport(kind: 'actions' | 'schedule' | 'report') {
    const path = await save({
      defaultPath: kind === 'actions'
        ? 'meeting-actions.csv'
        : kind === 'report'
          ? 'meeting-report.csv'
          : 'meeting-schedule.csv',
      filters: [{ name: t('meeting.exportFilterCsv'), extensions: ['csv'] }]
    }).catch(() => null);
    if (!path) return;
    try {
      const summary = kind === 'actions'
        ? await exportActions(path)
        : kind === 'report'
          ? await exportReport(path)
          : await exportSchedule(path);
      setNote(t('meeting.exported', { path: summary.path }));
    } catch {
      setNote(t('meeting.exportFailed'));
    }
  }

  function errorText(reason: unknown) {
    return typeof reason === 'object' && reason !== null && 'message' in reason && typeof reason.message === 'string'
      ? reason.message
      : t('meeting.exportFailed');
  }

  async function runBlankForm() {
    setNote('');
    const path = await save({
      defaultPath: 'meeting-minutes-maker.html',
      filters: [{ name: t('meeting.templateFilter'), extensions: ['html'] }]
    }).catch(() => null);
    if (!path) return;
    setTransferBusy('template');
    try {
      const summary = await exportMinutesBlank(path);
      setNote(t('meeting.templateExported', { path: summary.path }));
    } catch (reason) {
      setNote(errorText(reason));
    } finally {
      setTransferBusy(null);
    }
  }

  async function runReportHtml() {
    setNote('');
    const path = await save({
      defaultPath: `meeting-report-${reportFrom}.html`,
      filters: [{ name: t('meeting.reportFilterHtml'), extensions: ['html'] }]
    }).catch(() => null);
    if (!path) return;
    setReportBusy(true);
    try {
      const summary = await exportReportHtml(path, reportFrom, reportTo);
      setNote(t('meeting.reportHtmlExported', { path: summary.path }));
    } catch (reason) {
      setNote(errorText(reason));
    } finally {
      setReportBusy(false);
    }
  }

  async function chooseImport() {
    setNote('');
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: t('meeting.importFilter'), extensions: ['html', 'htm', 'json', 'xlsx', 'csv'] }]
    }).catch(() => null);
    if (typeof picked !== 'string') return;
    setTransferBusy('import');
    try {
      const summary = await importMinutes(picked, false);
      setPendingImport({ path: picked, summary });
    } catch (reason) {
      setNote(errorText(reason));
    } finally {
      setTransferBusy(null);
    }
  }

  async function runImport() {
    if (!pendingImport) return;
    setTransferBusy('import');
    try {
      const summary = await importMinutes(pendingImport.path, true);
      setNote(t('meeting.imported', {
        meetings: formatNumber(summary.updatedMeetings),
        newMeetings: formatNumber(summary.createdMeetings),
        created: formatNumber(summary.createdItems),
        updated: formatNumber(summary.updatedItems)
      }));
      setPendingImport(null);
    } catch (reason) {
      setNote(errorText(reason));
      setPendingImport(null);
    } finally {
      setTransferBusy(null);
    }
  }

  async function runSeed() {
    try {
      await seedPlan();
      setNote(t('meeting.seeded'));
    } catch {
      setNote(t('common.opFailed'));
    }
  }

  async function runGenerateOne(seriesId: string) {
    try {
      const created = await generateOccurrences(seriesId, null);
      setNote(t('meeting.seriesGenerated', { count: formatNumber(created) }));
    } catch {
      setNote(t('common.opFailed'));
    }
  }

  const listDialog = (
    <Dialog
      title={t('meeting.listTitle')}
      ariaLabelledBy="meetings-list-title"
      inline={mobile}
      restoreFocusRef={tileRef}
      onRequestClose={() => setOpen(false)}
      className="meetings-dialog"
      headerActions={
        selecting ? (
          <>
            <span className="meetings-select__count">
              {t('meeting.selectedCount', { count: formatNumber(selected.size) })}
            </span>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => setSelected(new Set(rows.map((meeting) => meeting.id)))}
            >
              {t('meeting.selectAll')}
            </button>
            <button
              type="button"
              className="btn btn-sm btn-danger"
              disabled={selected.size === 0}
              onClick={() => setConfirmBulk(true)}
            >
              <Trash2 aria-hidden="true" />
              {t('meeting.deleteSelected')}
            </button>
            <button
              type="button"
              className="good-icon-button"
              aria-label={t('meeting.cancelSelection')}
              title={t('meeting.cancelSelection')}
              onClick={exitSelection}
            >
              <X aria-hidden="true" />
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              className="good-icon-button"
              aria-label={t('meeting.select')}
              title={t('meeting.select')}
              onClick={() => setSelecting(true)}
            >
              <ListCheck aria-hidden="true" />
            </button>
            <button
              type="button"
              className="good-icon-button"
              aria-label={t('meeting.newMeeting')}
              title={t('meeting.newMeeting')}
              onClick={() => setEditing({ id: null })}
            >
              <Plus aria-hidden="true" />
            </button>
            {mobile ? null : (
              <button
                type="button"
                className="good-icon-button"
                aria-label={t('common.close')}
                title={t('common.close')}
                onClick={() => setOpen(false)}
              >
                <X aria-hidden="true" />
              </button>
            )}
          </>
        )
      }
      footer={
        <div className="meeting-dialog__footer">
          <span className="meeting-dialog__notes">
            {note ? <span role="status">{note}</span> : null}
            {failed ? meetings.message ?? t('meeting.readError') : null}
          </span>
          {mobile ? null : (
            <button type="button" className="btn" onClick={() => setOpen(false)}>{t('common.close')}</button>
          )}
        </div>
      }
    >
      <div className="meetings-tabs" role="tablist" aria-label={t('meeting.listTitle')}>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'meetings'}
          className="meetings-tab"
          data-active={tab === 'meetings'}
          onClick={() => setTab('meetings')}
        >
          {t('meeting.tabMeetings')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'actions'}
          className="meetings-tab"
          data-active={tab === 'actions'}
          onClick={() => setTab('actions')}
        >
          {t('meeting.tabActions')}
          {counts.overdue > 0 ? <span className="meetings-tab__badge">{formatNumber(counts.overdue)}</span> : null}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'plan'}
          className="meetings-tab"
          data-active={tab === 'plan'}
          onClick={() => setTab('plan')}
        >
          {t('meeting.tabPlan')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'report'}
          className="meetings-tab"
          data-active={tab === 'report'}
          onClick={() => setTab('report')}
        >
          {t('meeting.tabReport')}
        </button>
      </div>

      {tab === 'meetings' ? (
        <div className="meetings-list">
          {canBlankForm || canTransfer ? (
            <div className="meetings-actions__bar">
              {canBlankForm ? (
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={transferBusy !== null}
                  title={t('meeting.templateHint')}
                  onClick={() => void runBlankForm()}
                >
                  <Download aria-hidden="true" />
                  {t('meeting.templateExport')}
                </button>
              ) : null}
              {canTransfer ? (
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={transferBusy !== null}
                  title={t('meeting.importHint')}
                  onClick={() => void chooseImport()}
                >
                  <FolderOpen aria-hidden="true" />
                  {t('meeting.minutesImport')}
                </button>
              ) : null}
            </div>
          ) : null}
          {meetings.status === 'loading' && rows.length === 0 ? <p className="empty-copy">{t('meeting.loading')}</p> : null}
          {ready && rows.length === 0 ? <p className="empty-copy">{t('meeting.noMeetings')}</p> : null}
          {soon.length > 0 ? (
            <section className="meeting-group meeting-soon">
              <h4>
                <Bell aria-hidden="true" />
                {t('meeting.soonTitle')}
              </h4>
              {soon.map(renderRow)}
            </section>
          ) : null}
          {later.length > 0 ? (
            <section className="meeting-group">
              <h4>{t('meeting.upcoming')}</h4>
              {later.map(renderRow)}
            </section>
          ) : null}
          {past.length > 0 ? (
            <section className="meeting-group">
              <h4>{t('meeting.past')}</h4>
              {past.map(renderRow)}
            </section>
          ) : null}
        </div>
      ) : null}

      {tab === 'actions' ? (
        <div className="meetings-actions">
          <div className="meetings-actions__bar">
            <div className="meetings-filters" role="group" aria-label={t('meeting.tabActions')}>
              {(['open', 'overdue', 'all'] as ActionFilter[]).map((filter) => (
                <button
                  key={filter}
                  type="button"
                  className="meetings-filter"
                  data-active={actionFilter === filter}
                  onClick={() => setActionFilter(filter)}
                >
                  {t(`meeting.filter.${filter}`)}
                </button>
              ))}
            </div>
            <Select
              id="meetings-owner-filter"
              label={t('meeting.ownerFilter')}
              hideLabel
              searchable
              large
              options={ownerOptions}
              value={ownerFilter}
              onChange={setOwnerFilter}
            />
            <button type="button" className="btn btn-sm" onClick={() => void runExport('actions')}>
              <Download aria-hidden="true" />
              {t('meeting.exportActions')}
            </button>
          </div>
          <p className="meetings-actions__summary">
            {t('meeting.actionSummary', {
              open: formatNumber(counts.open + counts.inProgress),
              overdue: formatNumber(counts.overdue),
              done: formatNumber(counts.done)
            })}
          </p>
          {visibleActions.length === 0 ? <p className="empty-copy">{t('meeting.noActions')}</p> : null}
          <div className="meeting-action-list">{visibleActions.map(renderAction)}</div>
        </div>
      ) : null}

      {tab === 'plan' ? (
        <div className="meetings-plan">
          <div className="meetings-actions__bar">
            <span className="meetings-plan__hint">{t('meeting.planHint')}</span>
            {canManageSeries ? (
              <div className="meetings-plan__buttons">
                <button type="button" className="btn btn-sm" onClick={() => void runExport('schedule')}>
                  <Download aria-hidden="true" />
                  {t('meeting.exportSchedule')}
                </button>
                <button type="button" className="btn btn-sm" onClick={() => void runSeed()}>
                  <Repeat aria-hidden="true" />
                  {t('meeting.seedPlan')}
                </button>
                <button type="button" className="btn btn-sm btn-primary" onClick={() => setEditingSeries({ id: null })}>
                  <Plus aria-hidden="true" />
                  {t('meeting.seriesCreate')}
                </button>
              </div>
            ) : null}
          </div>
          {series.status === 'ready' && series.data.length === 0 ? (
            <div className="meetings-plan__empty">
              <p className="empty-copy">{t('meeting.noSeries')}</p>
              {canManageSeries ? (
                <button type="button" className="btn btn-primary" onClick={() => void runSeed()}>
                  <Repeat aria-hidden="true" />
                  {t('meeting.seedPlan')}
                </button>
              ) : null}
            </div>
          ) : null}
          {planByDay.map((group) => (
            <section key={group.weekday} className="meeting-group">
              <h4>{weekdayLabel(group.weekday)}</h4>
              <div className="meeting-plan-grid">
                {group.items.map((entry) => (
                  <div
                    key={entry.id}
                    className="meeting-plan-card"
                    data-active={entry.active}
                  >
                    <button
                      type="button"
                      className="meeting-plan-card__open"
                      onClick={() => setEditingSeries({ id: entry.id })}
                    >
                      <span className="meeting-plan-card__time">{entry.startTime}–{entry.endTime}</span>
                      <span className="meeting-plan-card__title">{entry.title}</span>
                      {entry.unit ? <span className="meeting-plan-card__unit">{entry.unit}</span> : null}
                      {entry.secretaryName || entry.secretaryRole ? (
                        <span className="meeting-plan-card__secretary">
                          {t('meeting.secretaryShort', { name: entry.secretaryName || entry.secretaryRole })}
                        </span>
                      ) : null}
                      <span className="meeting-plan-card__cadence">{cadenceLabel(entry.cadence)}</span>
                      {entry.untilDate ? (
                        <span className="meeting-plan-card__until">
                          {t('meeting.seriesUntil', { date: formatIsoDisplay(entry.untilDate) })}
                        </span>
                      ) : null}
                    </button>
                    {canManageSeries ? (
                      <button
                        type="button"
                        className="btn btn-sm meeting-plan-card__add"
                        disabled={!entry.active}
                        title={t('meeting.seriesAddHint')}
                        onClick={() => void runGenerateOne(entry.id)}
                      >
                        <CalendarRange aria-hidden="true" />
                        {t('meeting.seriesAdd')}
                      </button>
                    ) : null}
                  </div>
                ))}
              </div>
            </section>
          ))}
        </div>
      ) : null}

      {tab === 'report' ? (
        <div className="meetings-report">
          <div className="meetings-actions__bar">
            <div className="meetings-filters" role="group" aria-label={t('meeting.tabReport')}>
              {(['all', 'held', 'heldLate', 'planned', 'cancelled'] as ReportFilter[]).map((filter) => (
                <button
                  key={filter}
                  type="button"
                  className="meetings-filter"
                  data-active={reportFilter === filter}
                  onClick={() => setReportFilter(filter)}
                >
                  {t(`meeting.reportFilter.${filter}`)}
                </button>
              ))}
            </div>
            <p className="meetings-actions__summary">
              {t('meeting.reportSummary', {
                meetings: formatNumber(totals.meetings),
                open: formatNumber(totals.open),
                overdue: formatNumber(totals.overdue),
                done: formatNumber(totals.done)
              })}
            </p>
            {canReportHtml ? (
              <div className="meetings-report-range">
                <DatePicker
                  id="meeting-report-from"
                  label={t('meeting.reportFrom')}
                  hideLabel
                  value={reportFrom}
                  open={openReportPicker === 'from'}
                  onOpenChange={(next) => setOpenReportPicker(next ? 'from' : null)}
                  onChange={setReportFrom}
                />
                <DatePicker
                  id="meeting-report-to"
                  label={t('meeting.reportTo')}
                  hideLabel
                  value={reportTo}
                  open={openReportPicker === 'to'}
                  onOpenChange={(next) => setOpenReportPicker(next ? 'to' : null)}
                  onChange={setReportTo}
                />
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={reportBusy}
                  onClick={() => void runReportHtml()}
                >
                  <Download aria-hidden="true" />
                  {t('meeting.reportWeekly')}
                </button>
              </div>
            ) : null}
            <button type="button" className="btn btn-sm" onClick={() => void runExport('report')}>
              <Download aria-hidden="true" />
              {t('meeting.exportReport')}
            </button>
          </div>
          {report.length === 0 ? <p className="empty-copy">{t('meeting.reportEmpty')}</p> : null}
          {report.length > 0 && filteredReport.length === 0 ? <p className="empty-copy">{t('meeting.reportNoMatch')}</p> : null}
          <div className="meeting-report-list">
            {filteredReport.map((row) => (
              <button
                key={row.meetingId}
                type="button"
                className="meeting-report-row"
                data-status={row.status}
                onClick={() => setEditing({ id: row.meetingId })}
              >
                <span className="meeting-report-row__when">
                  <span>{formatIsoDisplay(row.startsAt.slice(0, 10))}</span>
                  <span className="meeting-report-row__time">{row.startsAt.slice(11, 16)}</span>
                </span>
                <span className="meeting-report-row__main">
                  <span className="meeting-report-row__title">{row.title}</span>
                  <span className="meeting-report-row__meta">
                    <span>
                      {t('meeting.reportAttendance', {
                        present: formatNumber(row.present + row.late),
                        total: formatNumber(row.attendees)
                      })}
                    </span>
                    {row.late > 0 ? <span>{t('meeting.reportLate', { count: formatNumber(row.late) })}</span> : null}
                    {row.absent > 0 ? <span>{t('meeting.reportAbsent', { count: formatNumber(row.absent) })}</span> : null}
                  </span>
                </span>
                <span className="meeting-report-row__stats">
                  <span className="meeting-report-chip" data-tone="open">
                    <ListCheck aria-hidden="true" />
                    {t('meeting.reportOpenChip', { count: formatNumber(row.actionsOpen) })}
                  </span>
                  <span className="meeting-report-chip" data-tone="done">
                    {t('meeting.reportDoneChip', { count: formatNumber(row.actionsDone) })}
                  </span>
                  {row.actionsOverdue > 0 ? (
                    <span className="meeting-report-chip" data-tone="late">
                      <AlertTriangle aria-hidden="true" />
                      {t('meeting.reportOverdueChip', { count: formatNumber(row.actionsOverdue) })}
                    </span>
                  ) : null}
                </span>
                <span className="meeting-report-row__status">{meetingStatusLabel(row.status)}</span>
              </button>
            ))}
          </div>
        </div>
      ) : null}
    </Dialog>
  );

  const dialogs = (
    <>
      {editing ? (
        <MeetingDialog
          meetingId={editing.id}
          restoreFocusRef={tileRef}
          onClose={() => {
            setEditing(null);
            void reload();
          }}
        />
      ) : null}
      {editingSeries ? (
        <MeetingSeriesDialog
          seriesId={editingSeries.id}
          restoreFocusRef={tileRef}
          onClose={() => {
            setEditingSeries(null);
            void reload();
          }}
        />
      ) : null}
      {rescheduling ? (() => {
        const target = meetings.data.find((meeting) => meeting.id === rescheduling);
        return target ? (
          <MeetingRescheduleDialog
            meeting={target}
            restoreFocusRef={tileRef}
            onClose={() => {
              setRescheduling(null);
              void reload();
            }}
          />
        ) : null;
      })() : null}
      {confirmBulk ? (
        <ConfirmDialog
          title={t('meeting.deleteSelectedTitle')}
          description={t('meeting.deleteSelectedBody', { count: formatNumber(selected.size) })}
          tone="danger"
          confirmLabel={t('common.delete')}
          busyLabel={t('common.saving')}
          busy={bulkBusy}
          onConfirm={() => void runBulkDelete()}
          onCancel={() => setConfirmBulk(false)}
        />
      ) : null}
      {pendingImport ? (
        <ConfirmDialog
          title={t('meeting.importPreviewTitle')}
          description={
            <div className="meeting-import-preview">
              <p>
                {t('meeting.importPreviewBody', {
                  newMeetings: formatNumber(pendingImport.summary.createdMeetings),
                  meetings: formatNumber(pendingImport.summary.updatedMeetings),
                  created: formatNumber(pendingImport.summary.createdItems),
                  updated: formatNumber(pendingImport.summary.updatedItems),
                  skipped: formatNumber(pendingImport.summary.skipped)
                })}
              </p>
              {pendingImport.summary.warnings.length > 0 ? (
                <div className="meeting-import-preview__warnings">
                  <strong>{t('meeting.importWarnings')}</strong>
                  <ul>
                    {pendingImport.summary.warnings.slice(0, 8).map((warning, index) => (
                      <li key={index}>{warning}</li>
                    ))}
                  </ul>
                </div>
              ) : null}
            </div>
          }
          confirmLabel={t('meeting.importConfirm')}
          busyLabel={t('meeting.importing')}
          busy={transferBusy === 'import'}
          onConfirm={() => void runImport()}
          onCancel={() => setPendingImport(null)}
        />
      ) : null}
    </>
  );

  if (mobile) {
    return (
      <div className="widget-content meetings-widget">
        {listDialog}
        {dialogs}
      </div>
    );
  }

  return (
    <div className="widget-content meetings-widget">
      <button
        ref={tileRef}
        type="button"
        className="meetings-tile meetings-tile--info"
        data-testid="meetings-tile"
        disabled={readOnly}
        aria-label={t('meeting.tileOpen', { count: formatNumber(upcoming.length) })}
        title={failed ? meetings.message ?? t('meeting.readError') : t('meeting.tileDetail', { count: formatNumber(upcoming.length) })}
        onClick={() => {
          setOpen(true);
          void reload();
        }}
      >
        <span className="meetings-tile__head">
          <span className="meetings-tile__icon" aria-hidden="true">
            <CalendarRange />
          </span>
          <span className="meetings-tile__label">{t('meeting.tileLabel')}</span>
          <span className="meetings-tile__badge" aria-hidden="true">
            {failed ? '!' : ready ? formatNumber(upcoming.length) : '…'}
          </span>
        </span>

        {next ? (
          <span className="meetings-tile__next">
            <span className="meetings-tile__next-title">{next.title}</span>
            <span className="meetings-tile__next-when">
              {meetingDay(next)} · {meetingTimeRange(next)}
            </span>
            {secretaryLabel(next) ? (
              <span className="meetings-tile__next-secretary">
                {t('meeting.secretaryShort', { name: secretaryLabel(next) })}
              </span>
            ) : null}
          </span>
        ) : (
          <span className="meetings-tile__empty">{t('meeting.tileNoNext')}</span>
        )}

        <span className="meetings-tile__stats">
          <span className="meetings-tile__stat">
            <b>{formatNumber(counts.open + counts.inProgress)}</b>
            <span>{t('meeting.tileActions')}</span>
          </span>
          <span className="meetings-tile__stat" data-tone={counts.overdue > 0 ? 'late' : 'calm'}>
            <b>{formatNumber(counts.overdue)}</b>
            <span>{t('meeting.tileOverdue')}</span>
          </span>
        </span>
      </button>

      {open ? listDialog : null}
      {dialogs}
    </div>
  );
}
