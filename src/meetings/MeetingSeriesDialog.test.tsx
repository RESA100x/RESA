import { render, screen, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { RepositoryProvider } from '../data/RepositoryContext';
import type { NowlyRepository } from '../data/nowly-repository';
import { emptyContactProfile, type Contact } from '../phonebook/contact-model';
import { MeetingSeriesDialog } from './MeetingSeriesDialog';
import type { MeetingSeries } from './meeting-model';

function series(overrides: Partial<MeetingSeries> = {}): MeetingSeries {
  return {
    id: 's1',
    title: 'انبار',
    unit: '',
    agenda: '',
    location: 'دفتر شرکت',
    weekday: 0,
    startTime: '06:30',
    endTime: '07:30',
    cadence: 'weekly',
    anchorDate: '2026-12-06',
    projectId: null,
    secretaryContactId: 'c1',
    secretaryName: 'علیرضا صارم',
    secretaryRole: 'مسئول انبار',
    secretaryPhone: '09152162860',
    attendees: [{ contactId: 'c2', required: true }],
    active: true,
    untilDate: '2028-12-19',
    agendaItems: [],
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

function repository(rows: MeetingSeries[], contacts: Contact[]) {
  const repo = {
    listMeetings: vi.fn(async () => []),
    listMeetingSeries: vi.fn(async () => rows),
    listContacts: vi.fn(async () => contacts),
    listProjects: vi.fn(async () => []),
    saveMeetingSeries: vi.fn(async (_id: string | null, draft: unknown) => ({ ...series(), ...(draft as object) }))
  };
  return repo as unknown as NowlyRepository & typeof repo;
}

function renderDialog(repo: NowlyRepository, seriesId: string | null) {
  function Wrapper({ children }: { children: ReactNode }) {
    return <RepositoryProvider repository={repo}>{children}</RepositoryProvider>;
  }
  const onClose = vi.fn();
  render(<MeetingSeriesDialog seriesId={seriesId} onClose={onClose} />, { wrapper: Wrapper });
  return { onClose };
}

describe('MeetingSeriesDialog', () => {
  it('fills the editor once the series list resolves', async () => {
    // The dialog mounts before its own useMeetings() fetch resolves, so the
    // first render has no series row. The form must still seed itself from the
    // row that arrives a moment later — otherwise the editor opens blank and
    // saving wipes the time, secretary and attendees.
    renderDialog(repository([series()], [contact('c1', 'علیرضا صارم'), contact('c2', 'حسن بلخاری')]), 's1');

    await waitFor(() => expect(document.getElementById('series-start')).toHaveTextContent('06:30'));
    expect(document.getElementById('series-end')).toHaveTextContent('07:30');
    expect(document.getElementById('series-secretary')).toHaveTextContent('علیرضا صارم');
    expect(document.getElementById('series-until')).toHaveTextContent('2028');
    expect(screen.getByText('حسن بلخاری')).toBeInTheDocument();
    expect(screen.getByDisplayValue('مسئول انبار')).toBeInTheDocument();
    expect(screen.getByDisplayValue('انبار')).toBeInTheDocument();
  });

  it('opens a blank form when creating a new series', async () => {
    renderDialog(repository([series()], []), null);
    await waitFor(() => expect(document.getElementById('series-start')).toHaveTextContent('09:00'));
  });
});
