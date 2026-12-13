import { t } from '../i18n';

// Module identifiers. Kept as a string so the layout machinery stays independent
// of the concrete set of built-in modules.
export type WidgetId = string;

export type WidgetCategory = 'builtin' | 'extension';

// --- Free-form tiling layout -------------------------------------------------

export const GRID_COLS = 12;
export const GRID_ROWS = 8;
export const GRID_GAP_PX = 16;

export type Rect = { x: number; y: number; w: number; h: number };

export type WidgetDefinition = {
  id: WidgetId;
  name: string;
  description: string;
  category: WidgetCategory;
  minW: number;
  minH: number;
  default: Rect;
};

export type ModuleLayout = { id: WidgetId } & Rect;
export type LayoutState = ModuleLayout[];

// Built-in modules always available in the picker.
export const builtinDefinitions: WidgetDefinition[] = [
  {
    id: 'calendar',
    get name() { return t('widget.calendar.name'); },
    get description() { return t('widget.calendar.desc'); },
    category: 'builtin',
    minW: 5,
    minH: 4,
    default: { x: 0, y: 0, w: 7, h: 8 }
  },
  {
    id: 'matrix',
    get name() { return t('widget.matrix.name'); },
    get description() { return t('widget.matrix.desc'); },
    category: 'builtin',
    minW: 3,
    minH: 3,
    default: { x: 7, y: 0, w: 5, h: 5 }
  },
  {
    id: 'notes',
    get name() { return t('widget.notes.name'); },
    get description() { return t('widget.notes.desc'); },
    category: 'builtin',
    minW: 2,
    minH: 2,
    default: { x: 7, y: 5, w: 5, h: 3 }
  }
];

// The kanban board is a built-in module, but unlike calendar / matrix / notes
// it is not part of the default layout: it is added from the module picker.
// Keeping it out of `builtinDefinitions` keeps `defaultLayout` a clean tiling
// of the three starting modules while still exposing kanban as placeable.
export const kanbanDefinition: WidgetDefinition = {
  id: 'kanban',
  get name() { return t('widget.kanban.name'); },
  get description() { return t('widget.kanban.desc'); },
  category: 'builtin',
  minW: 4,
  minH: 3,
  default: { x: 0, y: 0, w: 8, h: 5 }
};

// Optional extension modules the user can add or remove from the layout.
export const extensionDefinitions: WidgetDefinition[] = [];

// The full set of placeable modules: the built-ins plus the optional extension
// modules. Every module Nowly offers is built in, so this set is static.
export const timeDefinition: WidgetDefinition = {
  id: 'time',
  get name() { return t('widget.time.name'); },
  get description() { return t('widget.time.desc'); },
  category: 'builtin',
  minW: 2,
  minH: 2,
  default: { x: 0, y: 0, w: 4, h: 3 }
};

export function buildDefinitions(): WidgetDefinition[] {
  return [...builtinDefinitions, kanbanDefinition, timeDefinition, stickersDefinition, plantsDefinition, phonebookDefinition, libraryDefinition, reportsDefinition, archiveDefinition, projectsDefinition, meetingsDefinition, lessonsDefinition, financeDefinition, dashboardDefinition, ...extensionDefinitions];
}

// The dashboard is a page, not a launcher: it wants a few columns, and the
// content inside it scrolls. It is opt-in so a fresh workspace keeps the three
// starting modules.
export const dashboardDefinition: WidgetDefinition = {
  id: 'dashboard',
  get name() { return t('widget.dashboard.name'); },
  get description() { return t('widget.dashboard.desc'); },
  category: 'builtin',
  // A small cell is a live summary and a wide cell is the full page, so the
  // module can be added even to a layout with no 4x4 hole left.
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 6, h: 5 }
};

// Meetings is a launcher too: the cell carries the next-meeting count, the
// schedule and the editor open in modals.
export const meetingsDefinition: WidgetDefinition = {
  id: 'meetings',
  get name() { return t('widget.meetings.name'); },
  get description() { return t('widget.meetings.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

// The archive and the project list are launchers too: one cell, one glyph, the
// list and the history in a modal.
export const archiveDefinition: WidgetDefinition = {
  id: 'archive',
  get name() { return t('widget.archive.name'); },
  get description() { return t('widget.archive.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

export const projectsDefinition: WidgetDefinition = {
  id: 'projects',
  get name() { return t('widget.projects.name'); },
  get description() { return t('widget.projects.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

// Reports is a launcher like the phone book: one cell, one glyph, and the
// numbers live in the modal it opens.
export const reportsDefinition: WidgetDefinition = {
  id: 'reports',
  get name() { return t('widget.reports.name'); },
  get description() { return t('widget.reports.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

// The phone book is a one-cell launcher, not a list: a single grid cell has no
// room for rows, so the block itself only carries the icon and the count and
// opens the searchable list in a modal. That is the shape any future small
// block should copy — the cell stays a door, never a cramped page.
export const phonebookDefinition: WidgetDefinition = {
  id: 'phonebook',
  get name() { return t('widget.phonebook.name'); },
  get description() { return t('widget.phonebook.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

// The watering reminder is a module the user adds when they need it, like the
// board and the clock: a plant list is not part of a fresh workspace.
export const plantsDefinition: WidgetDefinition = {
  id: 'plants',
  get name() { return t('widget.plants.name'); },
  get description() { return t('widget.plants.desc'); },
  category: 'builtin',
  minW: 2,
  minH: 3,
  default: { x: 0, y: 0, w: 4, h: 5 }
};

// The library is both shapes at once: one cell is a launcher, a wider cell turns
// the same block into the shelf slideshow. minW/minH stay at 1 so the user can
// park it as an icon and grow it later.
export const libraryDefinition: WidgetDefinition = {
  id: 'library',
  get name() { return t('widget.library.name'); },
  get description() { return t('widget.library.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

export const stickersDefinition: WidgetDefinition = {
  id: 'stickers',
  get name() { return t('widget.stickers.name'); },
  get description() { return t('widget.stickers.desc'); },
  category: 'builtin',
  minW: 2,
  minH: 2,
  default: { x: 0, y: 0, w: 4, h: 3 }
};

// Lessons learned and the money ledger are launchers: one cell, one glyph, and
// the whole archive / ledger opens in a dialog.
export const lessonsDefinition: WidgetDefinition = {
  id: 'lessons',
  get name() { return t('widget.lessons.name'); },
  get description() { return t('widget.lessons.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

export const financeDefinition: WidgetDefinition = {
  id: 'finance',
  get name() { return t('widget.finance.name'); },
  get description() { return t('widget.finance.desc'); },
  category: 'builtin',
  minW: 1,
  minH: 1,
  default: { x: 0, y: 0, w: 1, h: 1 }
};

// The default layout the app ships with (built-in modules tiling the grid).
export const defaultLayout: LayoutState = builtinDefinitions.map((definition) => ({
  id: definition.id,
  ...definition.default
}));

export function getWidgetDefinition(
  id: WidgetId,
  definitions: WidgetDefinition[] = builtinDefinitions
): WidgetDefinition | undefined {
  return definitions.find((definition) => definition.id === id);
}

export function rectsOverlap(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

export function isWithinBounds(rect: Rect): boolean {
  return (
    rect.x >= 0 &&
    rect.y >= 0 &&
    rect.w >= 1 &&
    rect.h >= 1 &&
    rect.x + rect.w <= GRID_COLS &&
    rect.y + rect.h <= GRID_ROWS
  );
}

export function clampToBounds(rect: Rect): Rect {
  const w = Math.min(rect.w, GRID_COLS);
  const h = Math.min(rect.h, GRID_ROWS);
  const x = Math.min(Math.max(rect.x, 0), GRID_COLS - w);
  const y = Math.min(Math.max(rect.y, 0), GRID_ROWS - h);
  return { x, y, w, h };
}

// Can `id` occupy `rect` given the rest of `layout`? Enforces bounds, the
// module's own minimum size (when known), and no overlap with any other module.
export function canPlace(
  layout: LayoutState,
  id: WidgetId,
  rect: Rect,
  definitions: WidgetDefinition[] = builtinDefinitions
): boolean {
  if (!isWithinBounds(rect)) return false;
  const definition = getWidgetDefinition(id, definitions);
  if (definition && (rect.w < definition.minW || rect.h < definition.minH)) return false;
  return layout.every((item) => item.id === id || !rectsOverlap(item, rect));
}

// Find the first grid cell (row-major) where a `w`x`h` module fits without
// overlapping the existing layout. Returns null when the grid is full.
export function findFreeSlot(layout: LayoutState, w: number, h: number): Rect | null {
  const width = Math.min(w, GRID_COLS);
  const height = Math.min(h, GRID_ROWS);
  for (let y = 0; y + height <= GRID_ROWS; y += 1) {
    for (let x = 0; x + width <= GRID_COLS; x += 1) {
      const candidate = { x, y, w: width, h: height };
      if (layout.every((item) => !rectsOverlap(item, candidate))) return candidate;
    }
  }
  return null;
}

function isIntRect(value: unknown): value is Rect {
  if (typeof value !== 'object' || value === null) return false;
  const rect = value as Record<string, unknown>;
  return (
    Number.isInteger(rect.x) &&
    Number.isInteger(rect.y) &&
    Number.isInteger(rect.w) &&
    Number.isInteger(rect.h)
  );
}

// Clean a stored layout against the known definitions: drop entries with an
// unknown id, malformed rect, out-of-bounds rect, below-minimum size, duplicate
// id, or overlap with an already-accepted entry. Unlike the old MVP behavior
// this does NOT require every definition to be present — the layout is now a
// free subset of modules the user has chosen to show.
export function normalizeLayout(
  raw: unknown,
  definitions: WidgetDefinition[] = builtinDefinitions
): LayoutState {
  if (!Array.isArray(raw)) return [];
  const seen = new Set<WidgetId>();
  const result: LayoutState = [];
  for (const entry of raw) {
    if (typeof entry !== 'object' || entry === null) continue;
    const id = (entry as { id?: unknown }).id;
    if (typeof id !== 'string') continue;
    const definition = getWidgetDefinition(id, definitions);
    if (!definition) continue;
    if (!isIntRect(entry)) continue;
    if (seen.has(id)) continue;
    const { x, y, w, h } = entry as unknown as Rect;
    const rect = { x, y, w, h };
    if (!isWithinBounds(rect)) continue;
    if (w < definition.minW || h < definition.minH) continue;
    if (result.some((item) => rectsOverlap(item, rect))) continue;
    seen.add(id);
    result.push({ id, x, y, w, h });
  }
  return result;
}
