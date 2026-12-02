import { emptyContactProfile } from '../phonebook/contact-model';
import { useContacts } from '../phonebook/useContacts';
import { FinanceDialog } from './FinanceDialog';
import { useFinance } from './useFinance';

type Props = {
  entryId: string;
  onClose(): void;
};

/** A due-date chip on the calendar opens the ledger on that obligation. */
export function FinanceModalHost({ entryId, onClose }: Props) {
  const { entries, reload, createEntry, updateEntry, deleteEntry, addPayment, updatePayment, deletePayment } =
    useFinance();
  const { contacts, createContact } = useContacts();

  return (
    <FinanceDialog
      resource={entries}
      contacts={contacts.data}
      initialEntryId={entryId}
      onRetry={reload}
      onClose={onClose}
      onCreate={createEntry}
      onUpdate={updateEntry}
      onDelete={deleteEntry}
      onAddPayment={addPayment}
      onUpdatePayment={updatePayment}
      onDeletePayment={deletePayment}
      onCreateContact={(name) =>
        createContact({
          name,
          nickname: '',
          personality: 'individual',
          roles: [],
          isInternal: false,
          isFavorite: false,
          isActive: true,
          tags: [],
          photo: '',
          phone: '',
          extension: '',
          organization: '',
          jobTitle: '',
          companyName: '',
          email: '',
          address: '',
          birthday: '',
          categoryId: null,
          contractStatus: '',
          note: '',
          profile: emptyContactProfile()
        })
      }
    />
  );
}