import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ReactNode } from 'react';
import { RepositoryProvider } from '../data/RepositoryContext';
import type { NowlyRepository } from '../data/nowly-repository';
import { t } from '../i18n';
import type { Attachment } from '../lib/attachment';
import { EntityAttachments } from './EntityAttachments';
import { EntityLinks } from './EntityLinks';
import { TimesheetReport } from './Timesheet';
import { DashboardWidget } from '../dashboard/DashboardWidget';
import { TaskWorkspaceProvider } from '../tasks/TaskWorkspaceContext';
import type { Task } from '../tasks/task-model';
import type { DashboardSnapshot, EntityLink, TimeSummary } from './workspace-model';

function attachment(overrides: Partial<Attachment> = {}): Attachment {
  return {
    id: 'a'.repeat(32) + '.txt',
    fileName: 'contract.txt',
    relPath: 'attachments/contract.txt',
    byteSize: 2048,
    mime: 'text/plain',
    createdAt: '2026-12-01T10:00:00.000Z',
    ...overrides
  };
}

function renderWith(repository: Partial<NowlyRepository>, node: ReactNode) {
  return render(
    <RepositoryProvider repository={repository as NowlyRepository}>{node}</RepositoryProvider>
  );
}

describe('EntityAttachments', () => {
  it('lists attachments and uploads a picked file through the entity command', async () => {
    const addEntityAttachment = vi.fn(async () => attachment());
    const repository: Partial<NowlyRepository> = {
      listEntityAttachments: vi.fn(async () => [attachment()]),
      addEntityAttachment,
      readAttachment: vi.fn(async () => new Uint8Array([1, 2, 3])),
      openAttachment: vi.fn(async () => undefined)
    };
    const { container } = renderWith(
      repository,
      <EntityAttachments entityType="task" entityId="task-1" />
    );

    expect(await screen.findByText('contract.txt')).toBeInTheDocument();

    const input = container.querySelector('input[type="file"]') as HTMLInputElement;
    const file = new File([new Uint8Array([1, 2, 3])], 'notes.md', { type: 'text/markdown' });
    fireEvent.change(input, { target: { files: [file] } });

    await waitFor(() =>
      expect(addEntityAttachment).toHaveBeenCalledWith('task', 'task-1', 'notes.md', expect.any(Uint8Array))
    );
  });

  it('rejects a file type the backend would refuse, before uploading', async () => {
    const addEntityAttachment = vi.fn(async () => attachment());
    const repository: Partial<NowlyRepository> = {
      listEntityAttachments: vi.fn(async () => []),
      addEntityAttachment
    };
    const { container } = renderWith(
      repository,
      <EntityAttachments entityType="task" entityId="task-1" />
    );

    await screen.findByText(t('attachments.empty'));
    const input = container.querySelector('input[type="file"]') as HTMLInputElement;
    fireEvent.change(input, { target: { files: [new File(['x'], 'run.exe')] } });

    expect(addEntityAttachment).not.toHaveBeenCalled();
  });
});

describe('EntityLinks', () => {
  const taskLink: EntityLink = {
    entityType: 'task',
    entityId: 'task-1',
    title: 'Write the proposal',
    subtitle: '2026-12-05'
  };

  it('lists links and adds a searched record in both directions', async () => {
    const addEntityLink = vi.fn(async () => undefined);
    const searchEntityLinks = vi.fn(async () => [
      { entityType: 'contact' as const, entityId: 'c1', title: 'Sara', subtitle: '0912' }
    ]);
    const listEntityLinks = vi
      .fn()
      .mockResolvedValueOnce([taskLink])
      .mockResolvedValueOnce([
        taskLink,
        { entityType: 'contact', entityId: 'c1', title: 'Sara', subtitle: '0912' }
      ]);
    const repository: Partial<NowlyRepository> = {
      listEntityLinks,
      addEntityLink,
      searchEntityLinks
    };
    renderWith(repository, <EntityLinks entityType="task" entityId="task-1" />);

    expect(await screen.findByText('Write the proposal')).toBeInTheDocument();

    const input = screen.getByRole('searchbox');
    await userEvent.type(input, 'Sara');

    const result = await screen.findByText('Sara');
    await userEvent.click(result);

    await waitFor(() =>
      expect(addEntityLink).toHaveBeenCalledWith('task', 'task-1', 'contact', 'c1')
    );
  });
});

describe('TimesheetReport', () => {
  it('shows the total and the split by project', async () => {
    const summary: TimeSummary = {
      totalSeconds: 5400,
      entryCount: 2,
      byProject: [
        { projectId: 'p1', projectName: 'Website', seconds: 3600 },
        { projectId: null, projectName: 'No project', seconds: 1800 }
      ],
      byDay: [{ date: '2026-12-03', seconds: 5400 }],
      running: null
    };
    const repository: Partial<NowlyRepository> = {
      getTimeSummary: vi.fn(async () => summary)
    };
    renderWith(repository, <TimesheetReport days={30} />);

    expect(await screen.findByText('Website')).toBeInTheDocument();
    expect(screen.getByText('No project')).toBeInTheDocument();
  });
});

describe('DashboardWidget', () => {
  it('renders the today snapshot', async () => {
    const snapshot: DashboardSnapshot = {
      today: '2026-12-03',
      generatedAt: '2026-12-03T08:00:00.000Z',
      events: [
        { id: 'e1', title: 'Standup', startAt: '2026-12-03T09:00:00', endAt: '2026-12-03T09:15:00', allDay: false, color: '#2563eb' }
      ],
      tasks: { open: 7, overdue: 2, dueToday: 3, completedToday: 4 },
      week: [
        { date: '2026-12-02', due: 2, completed: 1 },
        { date: '2026-12-03', due: 3, completed: 4 }
      ],
      trend: [{ date: '2026-12-03', due: 0, completed: 4 }],
      projects: { active: 3, late: 1 },
      finance: { receivable: 1200000, payable: 500000 },
      time: {
        todaySeconds: 3600,
        weekSeconds: 7200,
        runningTask: null,
        runningProject: null,
        runningStartedAt: null
      }
    };
    const repository: Partial<NowlyRepository> = {
      getDashboardSnapshot: vi.fn(async () => snapshot)
    };
    renderWith(repository, <DashboardWidget />);

    expect(await screen.findByText('Standup')).toBeInTheDocument();
    expect(screen.getByText('7')).toBeInTheDocument();
    expect(screen.getByText('2')).toBeInTheDocument();
  });

  it('opens the list behind a counter and shows the tasks in that bucket', async () => {
    const snapshot: DashboardSnapshot = {
      today: '2026-12-03',
      generatedAt: '2026-12-03T08:00:00.000Z',
      events: [],
      tasks: { open: 2, overdue: 1, dueToday: 1, completedToday: 0 },
      week: [],
      trend: [],
      projects: { active: 0, late: 0 },
      finance: { receivable: 0, payable: 0 },
      time: {
        todaySeconds: 0,
        weekSeconds: 0,
        runningTask: null,
        runningProject: null,
        runningStartedAt: null
      }
    };
    const makeTask = (id: string, title: string, dueDate: string | null): Task => ({
      id,
      title,
      description: '',
      priority: 'important_urgent',
      dueDate,
      completed: false,
      completedAt: null,
      laneId: null,
      boardPosition: 0,
      tagIds: [],
      steps: [],
      status: 'open',
      projectId: null,
      createdAt: '2026-12-01T00:00:00.000Z',
      updatedAt: '2026-12-01T00:00:00.000Z'
    });
    const repository: Partial<NowlyRepository> = {
      getDashboardSnapshot: vi.fn(async () => snapshot),
      getTaskWorkspaceSnapshot: vi.fn(async () => ({
        tasks: [
          makeTask('t-late', 'Late contract review', '2026-11-28'),
          makeTask('t-today', 'Send the minutes', '2026-12-03')
        ],
        lanes: [],
        tags: [],
        defaultLaneId: null,
        viewPreferences: {}
      }))
    };
    render(
      <RepositoryProvider repository={repository as NowlyRepository}>
        <TaskWorkspaceProvider>
          <DashboardWidget />
        </TaskWorkspaceProvider>
      </RepositoryProvider>
    );

    const overdue = await screen.findByRole('button', { name: new RegExp(t('dashboard.overdue')) });
    await userEvent.click(overdue);

    expect(await screen.findByText('Late contract review')).toBeInTheDocument();
    expect(screen.queryByText('Send the minutes')).not.toBeInTheDocument();
  });
});
