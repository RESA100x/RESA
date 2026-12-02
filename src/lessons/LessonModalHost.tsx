import { useContacts } from '../phonebook/useContacts';
import { useProjects } from '../projects/useProjects';
import { LessonsDialog } from './LessonsDialog';
import { useLessons } from './useLessons';

type Props = {
  lessonId: string;
  onClose(): void;
};

/** The calendar's review chip opens the same archive, focused on that lesson. */
export function LessonModalHost({ lessonId, onClose }: Props) {
  const { lessons, reload, createLesson, updateLesson, deleteLesson, logRecurrence } = useLessons();
  const { projects } = useProjects();
  const { contacts } = useContacts();

  return (
    <LessonsDialog
      resource={lessons}
      projects={projects.data}
      contacts={contacts.data}
      initialLessonId={lessonId}
      onRetry={reload}
      onClose={onClose}
      onCreate={createLesson}
      onUpdate={updateLesson}
      onDelete={deleteLesson}
      onLogRecurrence={logRecurrence}
    />
  );
}