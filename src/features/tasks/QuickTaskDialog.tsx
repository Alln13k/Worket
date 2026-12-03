// Ctrl+Maj+N from anywhere: one line, a project, done.
import { useEffect, useState } from "react";
import { useProjects } from "@/lib/queries";
import { Dialog } from "@/components/Dialog";
import { useUi } from "@/app/store";
import { QuickAdd } from "./QuickAdd";
import { useTaskActions } from "./useTaskActions";

export function QuickTaskDialog() {
  const quick = useUi((s) => s.quickTask);
  const setQuick = useUi((s) => s.setQuickTask);
  const { data: projects = [] } = useProjects();
  const [projectId, setProjectId] = useState<string | null>(null);
  const actions = useTaskActions();

  useEffect(() => {
    if (quick) setProjectId(quick.projectId);
  }, [quick]);

  if (!quick) return null;
  return (
    <Dialog
      open
      onClose={() => setQuick(null)}
      title="Nouvelle tâche"
      description="Ajoutez « demain », « lundi », « 15/01 », « !haute » ou « #étiquette » à la fin."
    >
      <div className="quick-task">
        <QuickAdd
          projectId={projectId}
          placeholder="Que faut-il faire ?"
          autoFocus
          onCreated={(t) => {
            actions.createdToast(t);
            setQuick(null);
          }}
        />
        <label className="field">
          <span>Projet</span>
          <select
            className="select"
            value={projectId ?? ""}
            onChange={(e) => setProjectId(e.target.value || null)}
          >
            <option value="">Aucun (tâche personnelle)</option>
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
      </div>
    </Dialog>
  );
}
