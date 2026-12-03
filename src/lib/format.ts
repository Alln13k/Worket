// French, human formatting helpers. Pure functions (tested in format.test.ts).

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

function startOfDay(d: Date): number {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

function daysBetween(a: Date, b: Date): number {
  return Math.round((startOfDay(b) - startOfDay(a)) / 86_400_000);
}

export function relativeTime(iso: string, now: Date = new Date()): string {
  const d = new Date(iso);
  const secs = Math.round((now.getTime() - d.getTime()) / 1000);
  if (secs < 60) return "à l'instant";
  const mins = Math.round(secs / 60);
  const days = daysBetween(d, now);
  if (days === 0) {
    if (mins < 60) return `il y a ${mins} min`;
    return `il y a ${Math.floor(mins / 60)} h`;
  }
  if (days === 1) return "hier";
  if (days < 7) return `il y a ${days} jours`;
  return `le ${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}`;
}

/** "aujourd'hui", "hier", "il y a 3 jours", "le 10 nov." — for sentences. */
export function dayPhrase(iso: string, now: Date = new Date()): string {
  const d = new Date(iso);
  const days = daysBetween(d, now);
  if (days <= 0) return "aujourd'hui";
  if (days === 1) return "hier";
  if (days < 7) return `il y a ${days} jours`;
  const sameYear = d.getFullYear() === now.getFullYear();
  return `le ${d.getDate()} ${MONTHS[d.getMonth()]}${sameYear ? "" : ` ${d.getFullYear()}`}`;
}

export function timeOfDay(iso: string): string {
  const d = new Date(iso);
  return `${d.getHours()} h ${String(d.getMinutes()).padStart(2, "0")}`;
}

export function formatDuration(secs: number): string {
  if (secs < 60) return "moins d'une minute";
  const mins = Math.round(secs / 60);
  if (mins < 60) return `${mins} min`;
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  return m === 0 ? `${h} h` : `${h} h ${String(m).padStart(2, "0")}`;
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} o`;
  if (n < 1024 * 1024) return `${Math.round(n / 1024)} Ko`;
  if (n < 1024 ** 3) return `${Math.round(n / 1024 / 1024)} Mo`;
  return `${(n / 1024 ** 3).toFixed(1)} Go`;
}

export function greeting(now: Date = new Date()): string {
  const h = now.getHours();
  return h >= 5 && h < 18 ? "Bonjour" : "Bonsoir";
}

export function fileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function dirName(path: string): string {
  const i = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return i < 0 ? "" : path.slice(0, i);
}

export function activityLabel(e: {
  kind: string;
  path: string | null;
  detail: string | null;
}): string {
  const f = e.path ? fileName(e.path) : "";
  switch (e.kind) {
    case "project_created":
      return "Projet créé";
    case "project_archived":
      return "Projet archivé";
    case "project_restored":
      return "Projet restauré";
    case "project_relinked":
      return "Dossier du projet relié";
    case "status_changed":
      return `Statut : ${statusLabel(e.detail ?? "")}`;
    case "file_created":
      return `${f} ajouté`;
    case "file_modified":
      return `${f} modifié`;
    case "file_deleted":
      return `${f} supprimé`;
    case "file_renamed":
      return e.detail
        ? `${fileName(e.detail)} renommé en ${f}`
        : `${f} renommé`;
    case "file_opened":
      return `${fileName(e.detail ?? "")} ouvert`;
    case "opened_in_app":
      return f ? `${f} ouvert dans ${e.detail}` : `Ouvert dans ${e.detail}`;
    case "assistant_action":
      return e.detail ? `Assistant : ${e.detail}` : "Action de l'assistant";
    case "session_started":
      return "Session commencée";
    case "session_ended":
      return e.detail ? `Session terminée : ${e.detail}` : "Session terminée";
    case "note_created":
      return e.detail ? `Note : ${e.detail}` : "Note ajoutée";
    case "checkpoint_saved":
      return `Point d'étape : ${e.detail}`;
    case "objective_added":
      return `Objectif ajouté : ${e.detail}`;
    case "objective_done":
      return `Objectif atteint : ${e.detail}`;
    case "resource_added":
      return `Ressource ajoutée : ${e.detail}`;
    case "dna_updated":
      return `DNA mis à jour : ${e.detail}`;
    case "command_started":
      return `Commande lancée : ${e.detail}`;
    case "command_done":
      return `Terminé : ${e.detail}`;
    case "command_failed":
      return `Échec : ${e.detail}`;
    case "command_stopped":
      return `Arrêté : ${e.detail}`;
    case "profile_started":
      return `Profil lancé : ${e.detail}`;
    default:
      return e.kind;
  }
}

export const STATUS_LABELS: Record<string, string> = {
  idea: "Idée",
  active: "En cours",
  paused: "En pause",
  done: "Terminé",
};

export function statusLabel(s: string): string {
  return STATUS_LABELS[s] ?? s;
}
