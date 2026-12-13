import { AlertTriangle, BarChart3, CalendarDays, Check, Clock3, RefreshCw, Timer, Wallet, X } from '../components/icons';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useNowlyRepository } from '../data/RepositoryContext';
import { formatNumber, t } from '../i18n';
import { formatIsoDisplay } from '../lib/calendar-system';
import { requestModal } from '../lib/modal-store';
import { useOptionalTaskWorkspace } from '../tasks/TaskWorkspaceContext';
import { taskStatus } from '../tasks/task-model';
import { clockLabel, hoursLabel } from '../workspace/Timesheet';
import type { DashboardSnapshot } from '../workspace/workspace-model';
import './dashboard.css';

function messageOf(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('common.opFailed');
}

function timeOf(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return '';
  return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
}

/** Local calendar date of an instant, `YYYY-MM-DD`. */
function localDate(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return '';
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}

type Bucket = 'open' | 'overdue' | 'dueToday' | 'completedToday';

/**
 * "My day": the one screen a manager opens the app for. Everything on it is
 * derived from the modules that own the data, so it can never disagree with
 * them; the snapshot is re-read on a timer and whenever a module announces a
 * write.
 */
export function DashboardWidget({ readOnly = false, mobile = false }: { readOnly?: boolean; mobile?: boolean }) {
  const repository = useNowlyRepository();
  const workspace = useOptionalTaskWorkspace();
  const [snapshot, setSnapshot] = useState<DashboardSnapshot | null>(null);
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState('');
  const [tick, setTick] = useState(0);
  // A small cell is a live summary; a wide cell is the full page. The switch
  // follows the size the user gave the module, the same way the finance card
  // works, so the dashboard can be added to a full layout as a 1x1 too.
  const [wide, setWide] = useState(false);
  // Which counter's list is open. The list lives inside the module rather than
  // in a modal, so opening a task from it leaves the list where it was.
  const [expanded, setExpanded] = useState<Bucket | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const element = rootRef.current;
    if (!element || typeof ResizeObserver === 'undefined') {
      setWide(true);
      return;
    }
    const observer = new ResizeObserver((rows) => {
      setWide((rows[0]?.contentRect.width ?? 0) >= 380);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const supported = typeof repository.getDashboardSnapshot === 'function';

  // The counters come from the snapshot; the rows behind them come from the
  // board, filtered with the same rules the snapshot uses, so the number and
  // the list can never disagree.
  const buckets = useMemo(() => {
    const today = snapshot?.today ?? '';
    const tasks = workspace?.workspace.data.tasks ?? [];
    const open = tasks.filter((task) => !task.archivedAt && !task.completed);
    const byDue = (left: { dueDate: string | null }, right: { dueDate: string | null }) =>
      (left.dueDate ?? '9999-99-99').localeCompare(right.dueDate ?? '9999-99-99');
    return {
      available: tasks.length > 0,
      open: [...open].sort(byDue),
      overdue: open
        .filter((task) => task.dueDate && task.dueDate.slice(0, 10) < today)
        .sort(byDue),
      dueToday: open
        .filter((task) => task.dueDate?.slice(0, 10) === today)
        .sort(byDue),
      completedToday: tasks
        .filter((task) => !task.archivedAt && task.completedAt && localDate(task.completedAt) === today)
        .sort((left, right) => (right.completedAt ?? '').localeCompare(left.completedAt ?? ''))
    };
  }, [snapshot?.today, workspace?.workspace.data.tasks]);

  const load = useCallback(() => {
    if (!repository.getDashboardSnapshot) return;
    repository
      .getDashboardSnapshot()
      .then((value) => {
        setSnapshot(value);
        setStatus('ready');
        setError('');
      })
      .catch((failure) => {
        setError(messageOf(failure));
        setStatus('error');
      });
  }, [repository]);

  useEffect(() => {
    if (!supported) return;
    load();
    // The dashboard is a live page: a minute is short enough to feel current and
    // long enough to stay cheap.
    const interval = window.setInterval(load, 60_000);
    const onFocus = () => load();
    window.addEventListener('focus', onFocus);
    return () => {
      window.clearInterval(interval);
      window.removeEventListener('focus', onFocus);
    };
  }, [load, supported]);

  useEffect(() => {
    if (!supported) return;
    const events = ['timesheet-changed', 'finance-changed', 'meetings-changed', 'contacts-changed'];
    const disposers: Array<() => void> = [];
    for (const event of events) {
      listen(event, load)
        .then((dispose) => disposers.push(dispose))
        .catch(() => undefined);
    }
    return () => {
      for (const dispose of disposers) dispose();
    };
  }, [load, supported]);

  // The running-timer chip ticks locally; the snapshot itself is not re-read
  // every second.
  useEffect(() => {
    if (!snapshot?.time.runningStartedAt) return;
    const handle = window.setInterval(() => setTick((value) => value + 1), 1000);
    return () => window.clearInterval(handle);
  }, [snapshot?.time.runningStartedAt]);

  void tick;
  void readOnly;

  if (!supported) {
    return (
      <div className="widget-content dashboard-widget">
        <p className="dashboard__muted">{t('dashboard.unsupported')}</p>
      </div>
    );
  }

  if (status === 'error' && !snapshot) {
    return (
      <div className="widget-content dashboard-widget">
        <div className="dashboard__error" role="alert">
          <span>{error || t('dashboard.readError')}</span>
          <button type="button" className="good-button" onClick={load}>{t('common.retry')}</button>
        </div>
      </div>
    );
  }

  if (!snapshot) {
    return (
      <div className="widget-content dashboard-widget">
        <p className="dashboard__muted">{t('dashboard.loading')}</p>
      </div>
    );
  }

  const weekPeak = Math.max(
    1,
    ...snapshot.week.map((day) => Math.max(day.due, day.completed))
  );
  const trendPeak = Math.max(1, ...snapshot.trend.map((day) => day.completed));
  const runningSeconds = snapshot.time.runningStartedAt
    ? Math.max(0, Math.floor((Date.now() - Date.parse(snapshot.time.runningStartedAt)) / 1000))
    : 0;

  return (
    <div
      ref={rootRef}
      className={`widget-content dashboard-widget${mobile ? ' dashboard-widget--mobile' : ''}${wide ? '' : ' dashboard-widget--compact'}`}
    >
      <header className="dashboard__head">
        <div>
          <h3>{t('dashboard.title')}</h3>
          <p className="dashboard__date">{formatIsoDisplay(snapshot.today, 'long')}</p>
        </div>
        <button
          type="button"
          className="good-icon-button dashboard__refresh"
          aria-label={t('dashboard.refresh')}
          title={t('dashboard.refresh')}
          onClick={load}
        >
          <RefreshCw aria-hidden="true" />
        </button>
      </header>

      <div className={`dashboard__stats${wide ? '' : ' dashboard__stats--compact'}`}>
        <button
          type="button"
          className={`dashboard__stat${expanded === 'open' ? ' is-open' : ''}`}
          disabled={!buckets.available}
          aria-expanded={expanded === 'open'}
          aria-controls="dashboard-task-list"
          onClick={() => setExpanded((current) => (current === 'open' ? null : 'open'))}
        >
          <span className="dashboard__stat-label">{t('dashboard.open')}</span>
          <span className="dashboard__stat-value">{formatNumber(snapshot.tasks.open)}</span>
        </button>
        <button
          type="button"
          className={`dashboard__stat${snapshot.tasks.overdue > 0 ? ' is-danger' : ''}${expanded === 'overdue' ? ' is-open' : ''}`}
          disabled={!buckets.available}
          aria-expanded={expanded === 'overdue'}
          aria-controls="dashboard-task-list"
          onClick={() => setExpanded((current) => (current === 'overdue' ? null : 'overdue'))}
        >
          <span className="dashboard__stat-label">
            <AlertTriangle aria-hidden="true" />
            {t('dashboard.overdue')}
          </span>
          <span className="dashboard__stat-value">{formatNumber(snapshot.tasks.overdue)}</span>
        </button>
        <button
          type="button"
          className={`dashboard__stat${expanded === 'dueToday' ? ' is-open' : ''}`}
          disabled={!buckets.available}
          aria-expanded={expanded === 'dueToday'}
          aria-controls="dashboard-task-list"
          onClick={() => setExpanded((current) => (current === 'dueToday' ? null : 'dueToday'))}
        >
          <span className="dashboard__stat-label">{t('dashboard.dueToday')}</span>
          <span className="dashboard__stat-value">{formatNumber(snapshot.tasks.dueToday)}</span>
        </button>
        <button
          type="button"
          className={`dashboard__stat is-good${expanded === 'completedToday' ? ' is-open' : ''}`}
          disabled={!buckets.available}
          aria-expanded={expanded === 'completedToday'}
          aria-controls="dashboard-task-list"
          onClick={() => setExpanded((current) => (current === 'completedToday' ? null : 'completedToday'))}
        >
          <span className="dashboard__stat-label">
            <Check aria-hidden="true" />
            {t('dashboard.completedToday')}
          </span>
          <span className="dashboard__stat-value">{formatNumber(snapshot.tasks.completedToday)}</span>
        </button>
      </div>

      {expanded ? (
        <section className="dashboard__list" id="dashboard-task-list" aria-label={t(`dashboard.${expanded}`)}>
          <header className="dashboard__list-head">
            <h4>
              {t(`dashboard.${expanded}`)}
              <span className="dashboard__list-count">{formatNumber(buckets[expanded].length)}</span>
            </h4>
            <button
              type="button"
              className="good-icon-button"
              aria-label={t('dashboard.closeList')}
              title={t('dashboard.closeList')}
              onClick={() => setExpanded(null)}
            >
              <X aria-hidden="true" />
            </button>
          </header>
          {buckets[expanded].length === 0 ? (
            <p className="dashboard__muted">{t('dashboard.emptyList')}</p>
          ) : (
            <ul className="dashboard__list-rows">
              {buckets[expanded].slice(0, 60).map((task) => (
                <li key={task.id}>
                  <button
                    type="button"
                    className="dashboard__list-row"
                    disabled={readOnly}
                    title={readOnly ? task.title : t('dashboard.openTask', { title: task.title })}
                    onClick={() => requestModal({ type: 'task-open', taskId: task.id, trigger: null })}
                  >
                    <span className="dashboard__list-title">{task.title}</span>
                    <span className="dashboard__list-meta">
                      {task.dueDate ? (
                        <span className="dashboard__list-date">{formatIsoDisplay(task.dueDate.slice(0, 10), 'short')}</span>
                      ) : null}
                      <span className={`dashboard__list-status dashboard__list-status--${taskStatus(task)}`}>
                        {t(`taskStatus.${taskStatus(task)}` as const)}
                      </span>
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      ) : null}

      {snapshot.time.runningStartedAt ? (
        <div className="dashboard__running">
          <Timer aria-hidden="true" />
          <span className="dashboard__running-task">
            {snapshot.time.runningTask ?? snapshot.time.runningProject ?? t('timesheet.noTask')}
          </span>
          <span className="dashboard__running-clock" dir="ltr">{clockLabel(runningSeconds)}</span>
        </div>
      ) : (
        <div className="dashboard__running dashboard__running--idle">
          <Timer aria-hidden="true" />
          <span>{t('dashboard.noTimer')}</span>
          <span className="dashboard__running-clock">
            {t('dashboard.todayTime', { time: hoursLabel(snapshot.time.todaySeconds) })}
          </span>
        </div>
      )}

      {wide ? (
        <>
      <div className="dashboard__columns">
        <section className="dashboard__section" aria-labelledby="dashboard-events">
          <h4 id="dashboard-events">
            <CalendarDays aria-hidden="true" />
            {t('dashboard.events')}
          </h4>
          {snapshot.events.length === 0 ? (
            <p className="dashboard__muted">{t('dashboard.noEvents')}</p>
          ) : (
            <ul className="dashboard__events">
              {snapshot.events.map((event) => (
                <li key={event.id}>
                  <button
                    type="button"
                    className="dashboard__event"
                    disabled={readOnly}
                    title={t('dashboard.openDay')}
                    onClick={() => requestModal({ type: 'date', isoDate: snapshot.today, trigger: null })}
                  >
                    <span className="dashboard__event-dot" style={{ background: event.color }} aria-hidden="true" />
                    <span className="dashboard__event-title">{event.title}</span>
                    <span className="dashboard__event-time" dir="ltr">
                      {event.allDay ? t('dashboard.allDay') : timeOf(event.startAt)}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="dashboard__section" aria-labelledby="dashboard-week">
          <h4 id="dashboard-week">
            <BarChart3 aria-hidden="true" />
            {t('dashboard.week')}
          </h4>
          <div className="dashboard__bars" role="img" aria-label={t('dashboard.week')}>
            {snapshot.week.map((day) => (
              <button
                key={day.date}
                type="button"
                className="dashboard__bar-col"
                disabled={readOnly}
                title={t('dashboard.openDay')}
                onClick={() => requestModal({ type: 'date', isoDate: day.date, trigger: null })}
              >
                <span className="dashboard__bar-stack">
                  <span
                    className="dashboard__bar dashboard__bar--due"
                    style={{ height: `${Math.round((day.due / weekPeak) * 100)}%` }}
                    title={t('dashboard.dueCount', { count: formatNumber(day.due) })}
                  />
                  <span
                    className="dashboard__bar dashboard__bar--done"
                    style={{ height: `${Math.round((day.completed / weekPeak) * 100)}%` }}
                    title={t('dashboard.doneCount', { count: formatNumber(day.completed) })}
                  />
                </span>
                <span className="dashboard__bar-label">{formatIsoDisplay(day.date, 'short')}</span>
              </button>
            ))}
          </div>
          <div className="dashboard__legend">
            <span className="dashboard__legend-item dashboard__legend-item--due">{t('dashboard.due')}</span>
            <span className="dashboard__legend-item dashboard__legend-item--done">{t('dashboard.done')}</span>
          </div>
        </section>
      </div>

      <section className="dashboard__section dashboard__section--trend" aria-labelledby="dashboard-trend">
        <h4 id="dashboard-trend">
          <BarChart3 aria-hidden="true" />
          {t('dashboard.trend')}
        </h4>
        <div className="dashboard__trend" role="img" aria-label={t('dashboard.trend')}>
          {snapshot.trend.map((day) => (
            <span
              key={day.date}
              className="dashboard__trend-bar"
              style={{ height: `${Math.max(4, Math.round((day.completed / trendPeak) * 100))}%` }}
              title={t('dashboard.doneCount', { count: formatNumber(day.completed) })}
            />
          ))}
        </div>
      </section>

      <div className="dashboard__footer">
        <div className="dashboard__pill">
          <Clock3 aria-hidden="true" />
          {t('dashboard.weekTime', { time: hoursLabel(snapshot.time.weekSeconds) })}
        </div>
        <div className="dashboard__pill">
          {t('dashboard.projects', {
            active: formatNumber(snapshot.projects.active),
            late: formatNumber(snapshot.projects.late)
          })}
        </div>
        <div className="dashboard__pill">
          <Wallet aria-hidden="true" />
          {t('dashboard.finance', {
            receivable: formatNumber(snapshot.finance.receivable),
            payable: formatNumber(snapshot.finance.payable)
          })}
        </div>
      </div>
        </>
      ) : null}
    </div>
  );
}
