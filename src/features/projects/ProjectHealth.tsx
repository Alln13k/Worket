// Health dot + task progress, computed from recorded data only.
import { progressPct, projectHealth } from "@/lib/tasks";
import type { Project } from "@/lib/types";

export function ProjectHealth({
  project,
  withLabel = false,
}: {
  project: Project;
  withLabel?: boolean;
}) {
  const h = projectHealth(project);
  const pct = progressPct(project.tasksDone, project.tasksTotal);
  return (
    <span
      className={`health health--${h.level}`}
      title={`${h.label}${project.tasksTotal ? ` · ${project.tasksDone}/${project.tasksTotal} tâches` : ""}`}
    >
      {withLabel ? h.label : project.tasksTotal > 0 ? `${pct} %` : ""}
    </span>
  );
}
