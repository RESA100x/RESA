import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ContactDialog } from './ContactDialog';
import { createEmptyContactDraft, type Contact, type ContactCategory } from './contact-model';

const contact = {
  ...createEmptyContactDraft(),
  id: 'contact-1',
  name: 'رضا احمدی',
  phone: '09123456789',
  createdAt: 't',
  updatedAt: 't'
} as Contact;

const category = {
  id: 'cat-1',
  name: 'همکاران',
  color: '#4FC9DA',
  position: 0,
  createdAt: 't',
  updatedAt: 't'
} as ContactCategory;

function props() {
  return {
    categories: [category],
    contacts: [contact],
    onClose: vi.fn(),
    onCreate: vi.fn(async () => contact),
    onUpdate: vi.fn(async () => contact),
    onDelete: vi.fn(async () => undefined),
    onCreateCategory: vi.fn(async () => category),
    onUpdateCategory: vi.fn(async () => category),
    onDeleteCategory: vi.fn(async () => undefined)
  };
}

describe('ContactDialog', () => {
  it('keeps the typed draft when the parent rebuilds the mode object', async () => {
    const base = props();
    const { rerender } = render(<ContactDialog mode={{ type: 'edit', contact }} {...base} />);
    const name = screen.getAllByRole('textbox')[0] as HTMLInputElement;
    await userEvent.clear(name);
    await userEvent.type(name, 'متن نیمه‌کاره');

    // A background refresh hands the dialog a fresh object for the same record.
    rerender(<ContactDialog mode={{ type: 'edit', contact: { ...contact } }} {...base} />);

    expect((screen.getAllByRole('textbox')[0] as HTMLInputElement).value).toBe('متن نیمه‌کاره');
  });

  it('starts a fresh draft when a different contact is opened', async () => {
    const base = props();
    const other = { ...contact, id: 'contact-2', name: 'سارا محمدی' } as Contact;
    const { rerender } = render(<ContactDialog mode={{ type: 'edit', contact }} {...base} />);
    rerender(<ContactDialog mode={{ type: 'edit', contact: other }} {...base} />);
    expect((screen.getAllByRole('textbox')[0] as HTMLInputElement).value).toBe('سارا محمدی');
  });
});
