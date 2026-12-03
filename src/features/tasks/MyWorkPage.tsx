// "Mon travail": every open task, from all projects, by due date.
import { useState } from "react";
import { CheckSquare } from "lucide-react";
import { useTaskCounts, useTasks } from "@/lib/queries";
import { groupMyWork, WORK_GROUP_LABELS } from "@/lib/tasks";
import { EmptyState } from "@/components/EmptyState";
import { TaskRow } from "./TaskRow";
import { TaskDetail } from "./TaskDetail";
import { QuickAdd } from "./QuickAdd";
import { useTaskActions } from "./useTaskActions";

export function MyWorkPage() {
  const [open, setOpen] = useState<string | null>(null);
  const { data: tasks = [], isLoading } = useTasks({});
  const { data: counts } = useTaskCounts();
  const actions = useTaskActions();
  const groups = groupMyWork(tasks);

  const summary = !counts
    ? ""
    : counts.open === 0
      ? "Rien en attente."
      : [
          counts.overdue ? `${counts.overdue} en retard` : null,
          counts.today ? `${counts.today} pour aujourd'hui` : null,
          counts.doing ? `${counts.doing} en cours` : null,
          `${counts.open} ouvertes en tout`,
        ]
          .filter(Boolean)
          .join(" · ");

  return (
    <div className="page my-work">
      <div className="page-head">
        <div>
          <h1>Mon travail</h1>
          <p>{summary || "Les tâches de tous vos projets, par échéance."}</p>
        </div>
      </div>

      <QuickAdd projectId={null} placeholder="Ajouter une tâche personnelle" />

      {isLoading ? (
        <div className="spinner" />
      ) : groups.length === 0 ? (
        <EmptyState icon={<CheckSquare />} title="Tout est fait">
          Les tâches que vous créez ici ou dans un projet apparaissent sur cette
          page, rangées par échéance.
        </EmptyState>
      ) : (
        groups.map((g) => (
          <section key={g.key} className={`work-group work-group--${g.key}`}>
            <h2>
              {WORK_GROUP_LABELS[g.key]}{" "}
              <span className="faint">{g.tasks.length}</span>
            </h2>
            <div className="task-list glass glass--thin">
              {g.tasks.map((t) => (
                <TaskRow
                  key={t.id}
                  task={t}
                  showProject
                  onToggle={actions.toggleDone}
                  onOpen={(x) => setOpen(x.id)}
                />
              ))}
            </div>
          </section>
        ))
      )}
      <TaskDetail taskId={open} onClose={() => setOpen(null)} />
    </div>
  );
}
