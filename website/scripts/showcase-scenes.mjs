export const SHOWCASE_SLIDES = [
  ['workspace', '工作桌面', 'Workspace', '日历、四象限与便签，一起安排今天。', 'Plan your day with calendar, priorities and notes.', 'میزکار', 'تقویم، اولویت‌ها و یادداشت‌ها، همه برای برنامه‌ریزی امروز.'],
  ['kanban', '看板', 'Kanban', '按进度整理任务，让下一步一目了然。', 'Organize tasks by progress and see what comes next.', 'کانبان', 'کارها را بر اساس پیشرفت مرتب کنید و قدم بعدی را ببینید.'],
  ['notes', '笔记', 'Notes', '记录计划、想法与随手灵感。', 'Keep plans, ideas and inspiration close at hand.', 'یادداشت‌ها', 'برنامه‌ها، ایده‌ها و الهام‌های روزانه را نزدیک نگه دارید.'],
  ['time', '世界时钟', 'World clocks', '把不同时区的时间放在同一个桌面。', 'Keep multiple time zones on one workspace.', 'ساعت‌های جهانی', 'چند منطقهٔ زمانی را در یک میزکار داشته باشید.'],
  ['focus', '专注时段', 'Focus', '留出一段时间，专心完成重要的事。', 'Make time for what matters with a focus session.', 'تمرکز', 'با یک جلسهٔ تمرکز برای کارهای مهم وقت بگذارید.'],
  ['stickers', '贴纸', 'Stickers', '用文字贴纸，布置属于自己的工作桌面。', 'Make the workspace yours with text stickers.', 'استیکرها', 'با استیکرهای متنی میزکار را از خودتان کنید.'],
  ['project', '项目协作', 'Project planning', '日程、看板与笔记，汇聚项目的下一步。', 'Bring project milestones, tasks and decisions together.', 'برنامه‌ریزی پروژه', 'نقاط عطف، وظایف و تصمیم‌ها را کنار هم بیاورید.'],
  ['study', '学习桌面', 'Study workspace', '安排学习重点，记录思考，留出专注时间。', 'Prioritize learning, collect ideas and make room to focus.', 'میزکار مطالعه', 'اولویت‌های یادگیری را مرتب کنید و برای تمرکز جا باز کنید.']
];

// Scenes used by the Persian README. They are kept out of SHOWCASE_SLIDES so the
// public site keeps its eight reviewed slides and its per-language assets.
export const README_SCENES = ['plants', 'library', 'lessons', 'finance', 'phonebook', 'meetings', 'overview'];

const cell = (id, x, y, w, h) => ({ id, x, y, w, h });
const layouts = {
  workspace: [cell('calendar', 0, 0, 7, 8), cell('matrix', 7, 0, 5, 5), cell('notes', 7, 5, 5, 3)],
  kanban: [cell('kanban', 0, 0, 12, 8)],
  notes: [cell('notes', 0, 0, 12, 8)],
  time: [cell('time', 0, 0, 12, 8)],
  focus: [cell('time', 0, 0, 8, 8), cell('notes', 8, 0, 4, 8)],
  stickers: [cell('stickers', 0, 0, 12, 8)],
  project: [cell('calendar', 0, 0, 5, 8), cell('kanban', 5, 0, 7, 5), cell('notes', 5, 5, 7, 3)],
  study: [cell('matrix', 0, 0, 6, 5), cell('notes', 0, 5, 6, 3), cell('time', 6, 0, 6, 4), cell('stickers', 6, 4, 6, 4)],
  plants: [cell('plants', 0, 0, 6, 8), cell('calendar', 6, 0, 6, 8)],
  library: [cell('library', 0, 0, 5, 8), cell('calendar', 5, 0, 7, 8)],
  lessons: [cell('lessons', 0, 0, 5, 8), cell('calendar', 5, 0, 7, 8)],
  finance: [cell('finance', 0, 0, 5, 8), cell('calendar', 5, 0, 7, 8)],
  phonebook: [cell('phonebook', 0, 0, 1, 1), cell('calendar', 1, 0, 11, 8)],
  meetings: [cell('meetings', 0, 0, 1, 1), cell('calendar', 1, 0, 11, 8)],
  overview: [
    cell('calendar', 0, 0, 6, 8),
    cell('plants', 6, 0, 6, 4),
    cell('library', 6, 4, 3, 4),
    cell('lessons', 9, 4, 1, 1),
    cell('finance', 10, 4, 1, 1),
    cell('phonebook', 11, 4, 1, 1),
    cell('meetings', 9, 5, 1, 1),
    cell('notes', 9, 6, 3, 2)
  ]
};

// Launcher modules hide their content behind one cell; the capture opens the
// dialog so the README can show the real list instead of an empty tile.
const openWidgets = { phonebook: 'phonebook', meetings: 'meetings' };

export function getSceneLayout(sceneId) {
  if (!Object.hasOwn(layouts, sceneId)) throw new Error(`Unknown showcase scene: ${sceneId}`);
  return structuredClone(layouts[sceneId]);
}

export function getSceneOpenWidget(sceneId) {
  getSceneLayout(sceneId);
  return openWidgets[sceneId] ?? null;
}

export function screenshotPath(sceneId, language) {
  getSceneLayout(sceneId);
  if (!['zh', 'en', 'fa'].includes(language)) throw new Error(`Unsupported showcase language: ${language}`);
  return `screenshots/${language}/${sceneId}.png`;
}
