// Dashboard widgets: which exist, their default order, and the saved layout.

export const WIDGET_IDS = [
  "today",
  "week",
  "pinned",
  "active",
  "deadlines",
  "sessions",
  "ideas",
  "files",
  "notes",
] as const;
export type WidgetId = (typeof WIDGET_IDS)[number];

export interface WidgetSlot {
  id: WidgetId;
  visible: boolean;
  wide: boolean;
}

export const WIDGET_LABELS: Record<WidgetId, string> = {
  today: "Aujourd'hui",
  week: "Ma semaine",
  pinned: "Épinglés",
  active: "Projets en cours",
  deadlines: "Échéances",
  sessions: "Sessions récentes",
  ideas: "Dernières idées",
  files: "Fichiers récents",
  notes: "Notes rapides",
};

const WIDE_BY_DEFAULT: WidgetId[] = ["pinned"];

export const DEFAULT_LAYOUT: WidgetSlot[] = WIDGET_IDS.map((id) => ({
  id,
  visible: true,
  wide: WIDE_BY_DEFAULT.includes(id),
}));

/** Reads the saved layout, keeping its order and appending widgets it does not know yet. */
export function parseLayout(raw: string | null | undefined): WidgetSlot[] {
  let saved: unknown;
  try {
    saved = raw ? JSON.parse(raw) : null;
  } catch {
    saved = null;
  }
  if (!Array.isArray(saved)) return DEFAULT_LAYOUT;
  const out: WidgetSlot[] = [];
  for (const s of saved) {
    const id = s?.id as WidgetId;
    if (!WIDGET_IDS.includes(id) || out.some((w) => w.id === id)) continue;
    out.push({ id, visible: s.visible !== false, wide: s.wide === true });
  }
  for (const d of DEFAULT_LAYOUT)
    if (!out.some((w) => w.id === d.id)) out.push(d);
  return out;
}

/** Moves `id` just before `beforeId` (or to the end). */
export function moveWidget(
  layout: WidgetSlot[],
  id: WidgetId,
  beforeId: WidgetId | null,
): WidgetSlot[] {
  if (id === beforeId) return layout;
  const moving = layout.find((w) => w.id === id);
  if (!moving) return layout;
  const rest = layout.filter((w) => w.id !== id);
  const at = beforeId ? rest.findIndex((w) => w.id === beforeId) : -1;
  if (at < 0) return [...rest, moving];
  return [...rest.slice(0, at), moving, ...rest.slice(at)];
}
