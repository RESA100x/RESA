import { Play, Square, Timer } from '../components/icons';
import { useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useNowlyRepository } from '../data/RepositoryContext';
import { formatNumber, t } from '../i18n';
import type { TimeEntryView, TimeSummary } from './workspace-model';
import './workspace.css';

function messageOf(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('common.opFailed');
}

/** `HH:MM:SS` for a running timer. */
export function clockLabel(seconds: number) {
  const safe = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const rest = safe % 60;
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${pad(hours)}:${pad(minutes)}:${pad(rest)}`;
}

/** `2h 15m` / `45m` for a total. */
export function hoursLabel(seconds: number) {
  const safe = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  if (hours > 0) return t('timesheet.hoursMinutes', { hours: formatNumber(hours), minutes: formatNumber(minutes) });
  if (minutes > 0) return t('timesheet.minutes', { minutes: formatNumber(minutes) });
  return t('timesheet.seconds', { seconds: formatNumber(safe % 60) });
}

/**
 * Start/stop a timer for one task, right where the task is open.
 *
 * Only one timer runs at a time; starting this one closes whatever was running,
 * which is the rule the backend enforces too.
 */
export function TaskTimerButton({ taskId, readOnly = false }: { taskId: string; readOnly?: boolean }) {
  const repository = useNowlyRepository();
  const [running, setRunning] = useState<TimeEntryView | null>(null);
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const supported = typeof repository.startTimeEntry === 'function'
    && typeof repository.getRunningTimeEntry === 'function';

  const refresh = useCallback(() => {
    if (!repository.getRunningTimeEntry) return;
    repository
      .getRunningTimeEntry()
      .then(setRunning)
      .catch(() => undefined);
  }, [repository]);

  useEffect(() => {
    if (!supported) return;
    refresh();
    let unlisten: (() => void) | null = null;
    listen('timesheet-changed', () => refresh())
      .then((dispose) => {
        unlisten = dispose;
      })
      .catch(() => undefined);
    return () => {
      unlisten?.();
    };
  }, [refresh, supported]);

  useEffect(() => {
    if (!running) return;
    const handle = window.setInterval(() => setTick((value) => value + 1), 1000);
    return () => window.clearInterval(handle);
  }, [running]);

  if (!supported) return null;

  const active = running?.taskId === taskId;
  const elapsed = running
    ? Math.max(0, Math.floor((Date.now() - Date.parse(running.startedAt)) / 1000))
    : 0;

  async function toggle() {
    setBusy(true);
    setError('');
    try {
      if (active) {
        await repository.stopTimeEntry?.();
      } else {
        await repository.startTimeEntry?.(taskId);
      }
      refresh();
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setBusy(false);
    }
  }

  void tick;

  return (
    <div className={`task-timer${active ? ' is-running' : ''}`}>
      <button
        type="button"
        className={`good-button${active ? ' good-button--danger-ghost' : ''}`}
        disabled={readOnly || busy}
        aria-pressed={active}
        onClick={() => void toggle()}
      >
        {active ? <Square aria-hidden="true" /> : <Play aria-hidden="true" />}
        {active
          ? t('timesheet.stop', { time: clockLabel(elapsed) })
          : t('timesheet.start')}
      </button>
      {error ? <span role="alert" className="task-timer__error">{error}</span> : null}
    </div>
  );
}

function localRange(days: number) {
  const now = new Date();
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (days - 1));
  const end = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  return { from: start.toISOString(), to: end.toISOString() };
}

/** Totals by project and by day for the report window. */
export function TimesheetReport({ days }: { days: number }) {
  const repository = useNowlyRepository();
  const [summary, setSummary] = useState<TimeSummary | null>(null);
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState('');
  const supported = typeof repository.getTimeSummary === 'function';
  const lastDays = useRef(days);

  const load = useCallback(() => {
    if (!repository.getTimeSummary) return;
    const { from, to } = localRange(days);
    setStatus('loading');
    repository
      .getTimeSummary(from, to)
      .then((value) => {
        setSummary(value);
        setStatus('ready');
      })
      .catch((failure) => {
        setError(messageOf(failure));
        setStatus('error');
      });
  }, [repository, days]);

  useEffect(() => {
    if (!supported) return;
    lastDays.current = days;
    load();
  }, [load, supported, days]);

  useEffect(() => {
    if (!supported) return;
    let unlisten: (() => void) | null = null;
    listen('timesheet-changed', load)
      .then((dispose) => {
        unlisten = dispose;
      })
      .catch(() => undefined);
    return () => {
      unlisten?.();
    };
  }, [load, supported]);

  if (!supported) return null;

  const peak = summary
    ? Math.max(1, ...summary.byProject.map((row) => row.seconds))
    : 1;

  return (
    <section className="timesheet-report" aria-label={t('timesheet.title')}>
      <header className="timesheet-report__head">
        <h3>
          <Timer aria-hidden="true" />
          {t('timesheet.title')}
        </h3>
        {summary ? (
          <span className="timesheet-report__total">
            {t('timesheet.total', { time: hoursLabel(summary.totalSeconds) })}
          </span>
        ) : null}
      </header>
      {status === 'error' ? (
        <p role="alert" className="timesheet-report__error">{error}</p>
      ) : status === 'loading' || !summary ? (
        <p className="timesheet-report__muted">{t('timesheet.loading')}</p>
      ) : summary.entryCount === 0 ? (
        <p className="timesheet-report__muted">{t('timesheet.empty')}</p>
      ) : (
        <>
          {summary.running ? (
            <p className="timesheet-report__running">
              {t('timesheet.running', {
                task: summary.running.taskTitle ?? summary.running.projectName ?? t('timesheet.noTask')
              })}
            </p>
          ) : null}
          <ul className="timesheet-report__rows">
            {summary.byProject.map((row) => (
              <li key={row.projectId ?? 'none'} className="timesheet-report__row">
                <span className="timesheet-report__name">{row.projectName}</span>
                <span className="timesheet-report__track" aria-hidden="true">
                  <span
                    className="timesheet-report__fill"
                    style={{ width: `${Math.round((row.seconds / peak) * 100)}%` }}
                  />
                </span>
                <span className="timesheet-report__value">{hoursLabel(row.seconds)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}
