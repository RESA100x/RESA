import { useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useNowlyRepository } from '../data/RepositoryContext';
import { t } from '../i18n';
import type { Lesson, LessonDraft, LessonTaxonomy, LessonTaxonomyDraft } from './lesson-model';

export type LessonsResource = {
  status: 'loading' | 'ready' | 'error';
  data: Lesson[];
  message?: string;
};

function messageFrom(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
    ? error.message
    : t('lessons.readError');
}

function missing(command: string) {
  return new Error(t('lessons.unavailable', { command }));
}

export function useLessons() {
  const repository = useNowlyRepository();
  const [lessons, setLessons] = useState<LessonsResource>({ status: 'loading', data: [] });
  const [taxonomy, setTaxonomy] = useState<LessonTaxonomy[]>([]);
  const requestIdRef = useRef(0);

  const load = useCallback(
    async (silent: boolean) => {
      const requestId = ++requestIdRef.current;
      if (!silent) setLessons((current) => ({ status: 'loading', data: current.data }));
      try {
        const read = repository.listLessons;
        if (!read) throw missing('listLessons');
        const rows = await read.call(repository);
        if (requestId === requestIdRef.current) {
          setLessons({ status: 'ready', data: rows.map((lesson) => ({ ...lesson })) });
        }
      } catch (error) {
        if (!silent && requestId === requestIdRef.current) {
          setLessons((current) => ({ status: 'error', data: current.data, message: messageFrom(error) }));
        }
      }
    },
    [repository]
  );

  const loadTaxonomy = useCallback(async () => {
    const read = repository.listLessonTaxonomy;
    if (!read) return;
    try {
      setTaxonomy(await read.call(repository));
    } catch {
      // The archive still works without the custom vocabulary.
    }
  }, [repository]);

  useEffect(() => {
    void load(false);
    void loadTaxonomy();
  }, [load, loadTaxonomy]);

  // Review dates surface on the calendar from its own hook instance.
  useEffect(() => {
    let stop: (() => void) | null = null;
    let cancelled = false;
    void listen('lessons-changed', () => {
      void load(true);
      void loadTaxonomy();
    })
      .then((remove) => {
        if (cancelled) remove();
        else stop = remove;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [load, loadTaxonomy]);

  const createLesson = useCallback(
    async (draft: LessonDraft) => {
      const write = repository.createLesson;
      if (!write) throw missing('createLesson');
      const created = await write.call(repository, draft);
      await load(true);
      return created;
    },
    [load, repository]
  );

  const updateLesson = useCallback(
    async (lesson: Lesson, draft: LessonDraft) => {
      const write = repository.updateLesson;
      if (!write) throw missing('updateLesson');
      const updated = await write.call(repository, lesson.id, draft);
      await load(true);
      return updated;
    },
    [load, repository]
  );

  const deleteLesson = useCallback(
    async (lesson: Lesson) => {
      const write = repository.deleteLesson;
      if (!write) throw missing('deleteLesson');
      await write.call(repository, lesson.id);
      await load(true);
    },
    [load, repository]
  );

  const logRecurrence = useCallback(
    async (lesson: Lesson) => {
      const write = repository.logLessonRecurrence;
      if (!write) throw missing('logLessonRecurrence');
      const updated = await write.call(repository, lesson.id);
      await load(true);
      return updated;
    },
    [load, repository]
  );

  const createTaxonomy = useCallback(
    async (draft: LessonTaxonomyDraft) => {
      const write = repository.createLessonTaxonomy;
      if (!write) throw missing('createLessonTaxonomy');
      const created = await write.call(repository, draft);
      await loadTaxonomy();
      return created;
    },
    [loadTaxonomy, repository]
  );

  const updateTaxonomy = useCallback(
    async (id: string, draft: LessonTaxonomyDraft) => {
      const write = repository.updateLessonTaxonomy;
      if (!write) throw missing('updateLessonTaxonomy');
      const updated = await write.call(repository, id, draft);
      await loadTaxonomy();
      return updated;
    },
    [loadTaxonomy, repository]
  );

  const deleteTaxonomy = useCallback(
    async (id: string) => {
      const write = repository.deleteLessonTaxonomy;
      if (!write) throw missing('deleteLessonTaxonomy');
      await write.call(repository, id);
      await loadTaxonomy();
    },
    [loadTaxonomy, repository]
  );

  return {
    lessons,
    taxonomy,
    reload: () => load(false),
    createLesson,
    updateLesson,
    deleteLesson,
    logRecurrence,
    createTaxonomy,
    updateTaxonomy,
    deleteTaxonomy
  };
}
