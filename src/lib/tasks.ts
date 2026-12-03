// Task helpers: labels, due dates, "Mon travail" groups, quick-add parsing,
// project health. Pure functions (tested in tasks.test.ts).
import type {
  Priority,
  Project,
  Recurrence,
  Task,
  TaskInput,
  TaskStatus,
} from "./types";

export const TASK_STATUS_LABELS: Record<TaskStatus, string> = {
  todo: "À faire",
  doing: "En cours",
  done: "Terminé",
};

export const PRIORITY_LABELS: Record<Priority, string> = {
  low: "Basse",
  normal: "Normale",
  high: "Haute",
  critical: "Critique",
};

export const RECURRENCE_LABELS: Record<Recurrence, string> = {
  daily: "Tous les jours",
  weekly: "Toutes les semaines",
  monthly: "Tous les mois",
};

export const PRIORITY_RANK: Record<Priority, number> = {
  critical: 0,
  high: 1,
  normal: 2,
  low: 3,
};

const DAYS = ["dim.", "lun.", "mar.", "mer.", "jeu.", "ven.", "sam."];
const MONTHS = [
  "janv.",
  "févr.",
  "mars",
  "avr.",
  "mai",
  "juin",
  "juil.",
  "août",
  "sept.",
  "oct.",
  "nov.",
  "déc.",
];

/** Local calendar day as YYYY-MM-DD. */
export function isoDay(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function parseDay(s: string): Date {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
}

/** Whole days from today to `day` (negative when past). */
export function daysUntil(day: string, now: Date = new Date()): number {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  return Math.round((parseDay(day).getTime() - today.getTime()) / 86_400_000);
}

export type DueState = "overdue" | "today" | "soon" | "later";

export function dueState(
  day: string | null,
  now: Date = new Date(),
): DueState | null {
  if (!day) return null;
  const n = daysUntil(day, now);
  if (n < 0) return "overdue";
  if (n === 0) return "today";
  if (n <= 2) return "soon";
  return "later";
}

export function dueLabel(day: string, now: Date = new Date()): string {
  const n = daysUntil(day, now);
  if (n === 0) return "Aujourd'hui";
  if (n === 1) return "Demain";
  if (n === -1) return "Hier";
  if (n < 0) return `En retard de ${-n} j`;
  const d = parseDay(day);
  const year =
    d.getFullYear() === now.getFullYear() ? "" : ` ${d.getFullYear()}`;
  return `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}${year}`;
}

export type WorkGroupKey = "overdue" | "today" | "week" | "later" | "none";
export const WORK_GROUP_LABELS: Record<WorkGroupKey, string> = {
  overdue: "En retard",
  today: "Aujourd'hui",
  week: "Dans les 7 jours",
  later: "Plus tard",
  none: "Sans échéance",
};

/** Open tasks by due date, in progress first, then by priority. Empty groups are left out. */
export function groupMyWork(
  tasks: Task[],
  now: Date = new Date(),
): { key: WorkGroupKey; tasks: Task[] }[] {
  const order: WorkGroupKey[] = ["overdue", "today", "week", "later", "none"];
  const buckets = new Map<WorkGroupKey, Task[]>(order.map((k) => [k, []]));
  for (const t of tasks) {
    let key: WorkGroupKey = "none";
    if (t.dueDate) {
      const n = daysUntil(t.dueDate, now);
      key = n < 0 ? "overdue" : n === 0 ? "today" : n <= 7 ? "week" : "later";
    }
    buckets.get(key)!.push(t);
  }
  const rank = (t: Task) => (t.status === "doing" ? 0 : 1);
  return order
    .map((key) => ({
      key,
      tasks: buckets
        .get(key)!
        .slice()
        .sort(
          (a, b) =>
            rank(a) - rank(b) ||
            (a.dueDate ?? "").localeCompare(b.dueDate ?? "") ||
            PRIORITY_RANK[a.priority] - PRIORITY_RANK[b.priority] ||
            a.position - b.position,
        ),
    }))
    .filter((g) => g.tasks.length > 0);
}

const PRIORITY_WORDS: Record<string, Priority> = {
  "!basse": "low",
  "!normale": "normal",
  "!haute": "high",
  "!critique": "critical",
  "!": "high",
  "!!": "critical",
};
const WEEKDAYS = [
  "dimanche",
  "lundi",
  "mardi",
  "mercredi",
  "jeudi",
  "vendredi",
  "samedi",
];

function dateWord(word: string, now: Date): string | null {
  const w = word.toLowerCase().replace("’", "'");
  if (w === "aujourd'hui" || w === "auj") return isoDay(now);
  if (w === "demain") return isoDay(addDays(now, 1));
  if (w === "après-demain" || w === "apres-demain")
    return isoDay(addDays(now, 2));
  const wd = WEEKDAYS.indexOf(w);
  if (wd >= 0) {
    const ahead = (wd - now.getDay() + 7) % 7 || 7;
    return isoDay(addDays(now, ahead));
  }
  const m = /^(\d{1,2})\/(\d{1,2})$/.exec(w);
  if (m) {
    const day = Number(m[1]);
    const month = Number(m[2]) - 1;
    if (month < 0 || month > 11 || day < 1 || day > 31) return null;
    let d = new Date(now.getFullYear(), month, day);
    if (d.getMonth() !== month) return null;
    if (daysUntil(isoDay(d), now) < 0)
      d = new Date(now.getFullYear() + 1, month, day);
    return isoDay(d);
  }
  return null;
}

export interface QuickTask {
  title: string;
  priority: Priority | null;
  dueDate: string | null;
  tags: string[];
}

/**
 * "Écrire la doc !haute demain #doc" → title, priority, due date, tags.
 * Only words at the end are read, so a date in the middle of a sentence stays text.
 */
export function parseQuickTask(
  text: string,
  now: Date = new Date(),
): QuickTask {
  const words = text.trim().split(/\s+/).filter(Boolean);
  let priority: Priority | null = null;
  let dueDate: string | null = null;
  const tags: string[] = [];
  while (words.length > 1) {
    const w = words[words.length - 1];
    const lower = w.toLowerCase();
    if (/^#[\p{L}\p{N}_-]+$/u.test(w)) {
      tags.unshift(w.slice(1));
    } else if (!priority && lower in PRIORITY_WORDS) {
      priority = PRIORITY_WORDS[lower];
    } else if (!dueDate && dateWord(w, now)) {
      dueDate = dateWord(w, now);
    } else {
      break;
    }
    words.pop();
  }
  return { title: words.join(" ") || text.trim(), priority, dueDate, tags };
}

export function quickTaskInput(
  text: string,
  projectId: string | null,
  now: Date = new Date(),
): TaskInput {
  const q = parseQuickTask(text, now);
  return {
    projectId,
    title: q.title,
    priority: q.priority,
    dueDate: q.dueDate,
    tags: q.tags,
  };
}

export function taskToInput(t: Task): TaskInput {
  return {
    projectId: t.projectId,
    parentId: t.parentId,
    title: t.title,
    notes: t.notes,
    status: t.status,
    priority: t.priority,
    dueDate: t.dueDate,
    startDate: t.startDate,
    recurrence: t.recurrence,
    estimateMin: t.estimateMin,
    dependsOn: t.dependsOn,
    tags: t.tags,
  };
}

export type HealthLevel = "good" | "warn" | "risk" | "idle";

/** A short, honest reading of the project's state from recorded data only. */
export function projectHealth(
  p: Pick<
    Project,
    | "tasksTotal"
    | "tasksDone"
    | "tasksOverdue"
    | "deadline"
    | "status"
    | "lastOpenedAt"
    | "createdAt"
  >,
  now: Date = new Date(),
): { level: HealthLevel; label: string } {
  if (p.status === "done") return { level: "good", label: "Terminé" };
  if (p.deadline && daysUntil(p.deadline, now) < 0)
    return { level: "risk", label: "Échéance dépassée" };
  if (p.tasksOverdue > 0) {
    return {
      level: "warn",
      label:
        p.tasksOverdue === 1
          ? "1 tâche en retard"
          : `${p.tasksOverdue} tâches en retard`,
    };
  }
  if (
    p.deadline &&
    daysUntil(p.deadline, now) <= 7 &&
    p.tasksTotal > 0 &&
    p.tasksDone / p.tasksTotal < 0.7
  ) {
    return { level: "warn", label: "Échéance proche" };
  }
  const last = new Date(p.lastOpenedAt ?? p.createdAt);
  if (
    p.status === "active" &&
    now.getTime() - last.getTime() > 30 * 86_400_000
  ) {
    return { level: "idle", label: "Pas ouvert depuis un mois" };
  }
  return { level: "good", label: "Sur la bonne voie" };
}

export function progressPct(done: number, total: number): number {
  return total === 0 ? 0 : Math.round((done / total) * 100);
}
