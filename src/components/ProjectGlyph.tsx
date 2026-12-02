import type { Project } from "@/lib/types";

const FALLBACK_COLORS = ["#2b7786", "#e2802a", "#7a68d8", "#3d8a5f", "#c2413a", "#4a6fd1", "#b0803a"];

function colorFor(p: Pick<Project, "id" | "color">): string {
  if (p.color) return p.color;
  let h = 0;
  for (const ch of p.id) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return FALLBACK_COLORS[h % FALLBACK_COLORS.length];
}

export function ProjectGlyph({
  project,
  size = "md",
}: {
  project: Pick<Project, "id" | "name" | "icon" | "color">;
  size?: "sm" | "md" | "lg";
}) {
  const isEmoji = !!project.icon;
  const text = project.icon || project.name.trim().charAt(0).toUpperCase() || "?";
  return (
    <span
      aria-hidden="true"
      className={`glyph ${isEmoji ? "glyph--emoji" : ""} ${size !== "md" ? `glyph--${size}` : ""}`}
      style={{ ["--glyph-color" as string]: colorFor(project) }}
    >
      {text}
    </span>
  );
}
