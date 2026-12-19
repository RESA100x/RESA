import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { save } from '@tauri-apps/plugin-dialog';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { RepositoryProvider } from '../data/RepositoryContext';
import type { NowlyRepository } from '../data/nowly-repository';
import type { TaskWorkspaceSnapshot } from '../tasks/task-model';
import { TaskWorkspaceProvider } from '../tasks/TaskWorkspaceContext';
import { emptyContactProfile, type Contact } from '../phonebook/contact-model';
import { MeetingsWidget } from './MeetingsWidget';
import type { Meeting } from './meeting-model';

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }));

function meeting(overrides: Partial<Meeting> = {}): Meeting {
  return {
    id: 'm1',
    title: 'جلسهٔ هفتگی',
    agenda: '',
    minutes: '',
    location: 'اتاق ۲',
    startsAt: '2099-01-05T10:00',
    endsAt: '2099-01-05T11:00',
    status: 'planned',
    projectId: null,
    seriesId: null,
    occurrenceDate: null,
    secretaryContactId: null,
    secretaryName: '',
    secretaryRole: '',
    secretaryPhone: '',
    rescheduleNote: '',
    attendees: [],
    items: [],
    createdAt: '2026-11-01T08:00:00.000Z',
    updatedAt: '2026-11-01T08:00:00.000Z',
    ...overrides
  };
}

function contact(id: string, name: string): Contact {
  return {
    id,
    name,
    nickname: '',
    personality: 'individual',
    roles: ['colleague'],
    isInternal: true,
    isFavorite: false,
    isActive: true,
    tags: [],
    photo: '',
    organization: '',
    jobTitle: '',
    companyName: '',
    phone: '',
    extension: '',
    email: '',
    address: '',
    birthday: '',
    categoryId: null,
    contractStatus: '',
    note: '',
    profile: emptyContactProfile(),
    createdAt: '2026-11-01T08:00:00.000Z',
    updatedAt: '2026-11-01T08:00:00.000Z'
  };
}

const emptySnapshot: TaskWorkspaceSnapshot = {
  lanes: [],
  tasks: [],
  tags: [],
  defaultLaneId: null,
  viewPreferences: {}
};

function repository(meetings: Meeting[], contacts: Contact[] = []): NowlyRepository {
  return {
    listMeetings: vi.fn(async () => meetings),
    listContacts: vi.fn(async () => contacts),
    listProjects: vi.fn(async () => []),
    getTaskWorkspaceSnapshot: vi.fn(async () => emptySnapshot),
    saveMeeting: vi.fn(async (_id: string | null, draft: unknown) => ({ ...meeting(), ...(draft as object) }))
  } as unknown as NowlyRepository;
}

function renderWidget(repo: NowlyRepository) {
  function Wrapper({ children }: { children: ReactNode }) {
    return (
      <RepositoryProvider repository={repo}>
        <TaskWorkspaceProvider>{children}</TaskWorkspaceProvider>
      </RepositoryProvider>
    );
  }
  return render(<MeetingsWidget />, { wrapper: Wrapper });
}

describe('MeetingsWidget', () => {
  it('counts only upcoming meetings on the tile', async () => {
    renderWidget(repository([
      meeting({ id: 'future' }),
      meeting({ id: 'past', startsAt: '2020-01-01T10:00', endsAt: '2020-01-01T11:00' })
    ]));
    const tile = await screen.findByTestId('meetings-tile');
    await waitFor(() => expect(within(tile).getByText('1')).toBeInTheDocument());
  });

  it('opens the schedule and lists meetings with their place', async () => {
    const user = userEvent.setup();
    renderWidget(repository([meeting()]));
    await user.click(await screen.findByTestId('meetings-tile'));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('جلسهٔ هفتگی')).toBeInTheDocument();
    expect(within(dialog).getByText('اتاق ۲')).toBeInTheDocument();
  });

  it('opens the editor for a new meeting', async () => {
    const user = userEvent.setup();
    renderWidget(repository([meeting()], [contact('c1', 'سارا')]));
    await user.click(await screen.findByTestId('meetings-tile'));
    await user.click(screen.getByRole('button', { name: '新建会议' }));
    expect(await screen.findByLabelText('主题')).toBeInTheDocument();
  });

  it('lists open follow-ups in the actions tab', async () => {
    const user = userEvent.setup();
    renderWidget(repository([meeting({
      items: [{
        id: 'i1',
        kind: 'followup',
        title: 'ارسال صورت‌جلسه',
        ownerContactId: null,
        dueDate: '2020-01-01',
        taskId: null,
        status: 'open',
        progress: 30,
        closedAt: null,
        carriedFromMeetingId: null,
        position: 0
      }]
    })]));
    await user.click(await screen.findByTestId('meetings-tile'));
    await user.click(screen.getAllByRole('tab')[1]);
    expect(await screen.findByText('ارسال صورت‌جلسه')).toBeInTheDocument();
  });

  it('summarises attendance and actions per meeting in the report tab', async () => {
    const user = userEvent.setup();
    const repo = repository([meeting({ id: 'm1', title: 'جلسهٔ مالی' })]);
    (repo as unknown as { meetingReport: () => Promise<unknown> }).meetingReport = vi.fn(async () => [{
      meetingId: 'm1',
      title: 'جلسهٔ مالی',
      startsAt: '2026-11-20T09:00',
      status: 'held',
      attendees: 4,
      present: 2,
      late: 1,
      absent: 1,
      actions: 3,
      actionsOpen: 2,
      actionsDone: 1,
      actionsOverdue: 1
    }]);
    renderWidget(repo);
    await user.click(await screen.findByTestId('meetings-tile'));
    await user.click(screen.getAllByRole('tab')[3]);
    expect(await screen.findByText(/2 open actions/)).toBeInTheDocument();
    expect(screen.getByText('3 of 4 present')).toBeInTheDocument();
  });

  it('deletes several meetings from the selection mode', async () => {
    const user = userEvent.setup();
    const repo = repository([
      meeting({ id: 'a', title: 'جلسهٔ الف' }),
      meeting({ id: 'b', title: 'جلسهٔ ب' })
    ]);
    const deleteMeetings = vi.fn(async (ids: string[]) => ids.length);
    (repo as unknown as { deleteMeetings: typeof deleteMeetings }).deleteMeetings = deleteMeetings;
    renderWidget(repo);
    await user.click(await screen.findByTestId('meetings-tile'));
    await user.click(screen.getByRole('button', { name: 'Select several' }));
    await user.click(screen.getByRole('checkbox', { name: 'Select جلسهٔ الف' }));
    await user.click(screen.getByRole('checkbox', { name: 'Select جلسهٔ ب' }));
    await user.click(screen.getByRole('button', { name: 'Delete selected' }));
    await user.click(await screen.findByRole('button', { name: '删除' }));
    await waitFor(() => expect(deleteMeetings).toHaveBeenCalledWith(['a', 'b']));
  });

  it('moves a meeting and keeps the reason', async () => {
    const user = userEvent.setup();
    const repo = repository([meeting({ id: 'm1' })]);
    const saveMeeting = vi.fn(async (_id: string | null, draft: unknown) => ({ ...meeting(), ...(draft as object) }));
    (repo as unknown as { saveMeeting: typeof saveMeeting }).saveMeeting = saveMeeting;
    renderWidget(repo);
    await user.click(await screen.findByTestId('meetings-tile'));
    await user.click(screen.getByRole('button', { name: 'Reschedule meeting' }));
    const reason = await screen.findByLabelText('Reason for the change');
    await user.type(reason, 'تعطیلی');
    await user.click(screen.getByRole('button', { name: 'Move meeting' }));
    await waitFor(() =>
      expect(saveMeeting).toHaveBeenCalledWith('m1', expect.objectContaining({ rescheduleNote: 'تعطیلی' }))
    );
  });

  it('offers the HTML minutes form and the weekly HTML report', async () => {
    const user = userEvent.setup();
    const repo = repository([meeting({ id: 'm1', title: 'جلسهٔ مالی' })]);
    (repo as unknown as { exportMeetingMinutesForm: unknown }).exportMeetingMinutesForm = vi.fn(async (path: string) => ({ path, bytes: 1 }));
    const exportBlank = vi.fn(async (path: string) => ({ path, bytes: 1 }));
    (repo as unknown as { exportMeetingMinutesBlank: unknown }).exportMeetingMinutesBlank = exportBlank;
    (repo as unknown as { importMeetingMinutes: unknown }).importMeetingMinutes = vi.fn(async () => ({}));
    (repo as unknown as { exportMeetingReportHtml: unknown }).exportMeetingReportHtml = vi.fn(async (path: string) => ({ path, bytes: 1 }));
    (repo as unknown as { meetingReport: () => Promise<unknown> }).meetingReport = vi.fn(async () => []);
    renderWidget(repo);
    await user.click(await screen.findByTestId('meetings-tile'));
    const maker = await screen.findByRole('button', { name: /Minutes template/ });
    expect(maker).toBeInTheDocument();
    vi.mocked(save).mockResolvedValueOnce('/tmp/minutes-maker.html');
    await user.click(maker);
    await waitFor(() => expect(exportBlank).toHaveBeenCalledWith('/tmp/minutes-maker.html'));
    await user.click(screen.getAllByRole('tab')[3]);
    expect(await screen.findByRole('button', { name: /Weekly report \(HTML\)/ })).toBeInTheDocument();
  });
});
