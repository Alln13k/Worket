// Pure helpers for the ideas inbox.
import type { Idea, IdeaStatus } from "./types";

export const IDEA_STATUS_LABELS: Record<IdeaStatus, string> = {
  new: "Nouvelle",
  exploring: "À creuser",
  promising: "Prometteuse",
  dropped: "Écartée",
  converted: "Réalisée",
};

/** Statuses the user picks by hand ("converted" comes from a conversion). */
export const PICKABLE_IDEA_STATUSES = [
  "new",
  "exploring",
  "promising",
  "dropped",
] as const;

export const POTENTIAL_LABELS = [
  "Pas encore évalué",
  "Petit",
  "Intéressant",
  "Fort",
];

/** "Appli de recettes #cuisine" → title + tags. Only trailing tags count. */
export function parseQuickIdea(text: string): {
  title: string;
  tags: string[];
} {
  const words = text.trim().split(/\s+/).filter(Boolean);
  const tags: string[] = [];
  while (words.length > 1 && /^#[^#\s]+$/.test(words[words.length - 1])) {
    tags.unshift(words.pop()!.slice(1));
  }
  return { title: words.join(" "), tags: [...new Set(tags)] };
}

/** One plain line from a markdown body, cut on a word. */
export function ideaExcerpt(body: string, max: number): string {
  const plain = body
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^\s{0,3}(#{1,6}|[-*+]|\d+\.|>)\s+/gm, "")
    .replace(/[*_`~]/g, "")
    .replace(/\s+/g, " ")
    .trim();
  if (plain.length <= max) return plain;
  const cut = plain.slice(0, max);
  const space = cut.lastIndexOf(" ");
  return `${(space > max / 2 ? cut.slice(0, space) : cut).trimEnd()}…`;
}

/** What the assistant is asked when the user clicks "Analyser avec l'IA". */
export function ideaAnalysisPrompt(
  idea: Pick<Idea, "title" | "body" | "tags">,
): string {
  return [
    `Analyse cette idée : « ${idea.title} ».`,
    idea.body.trim() ? `Description :\n${idea.body.trim()}` : null,
    idea.tags.length ? `Étiquettes : ${idea.tags.join(", ")}.` : null,
    "Dis-moi en quelques points : ce qui la rend intéressante, les risques et inconnues, la plus petite version à essayer en premier, et ton avis (à creuser, prometteuse ou à écarter). Tu peux proposer des tâches si je décide de la lancer.",
  ]
    .filter(Boolean)
    .join("\n\n");
}
