// Edit an idea, rate it, and turn it into a project or a task.
import { useMemo, useState, type FormEvent } from "react";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowRight,
  CheckSquare,
  FolderPlus,
  Sparkles,
  Trash2,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { useProjects } from "@/lib/queries";
import {
  IDEA_STATUS_LABELS,
  PICKABLE_IDEA_STATUSES,
  POTENTIAL_LABELS,
} from "@/lib/ideas";
import type { Idea, IdeaInput } from "@/lib/types";
import { Dialog } from "@/components/Dialog";
import { Button } from "@/components/Button";
import { useUi } from "@/app/store";
import { useIdeaActions } from "./useIdeaActions";
import { Potential } from "./Potential";

export function IdeaDetail({
  ideaId,
  onClose,
}: {
  ideaId: string | null;
  onClose: () => void;
}) {
  const { data: idea } = useQuery({
    queryKey: ["ideas", "one", ideaId],
    queryFn: () => ipc.ideaGet(ideaId!),
    enabled: !!ideaId,
  });
  if (!ideaId || !idea) return null;
  return (
    <Editor key={`${idea.id}-${idea.status}`} idea={idea} onClose={onClose} />
  );
}

function toInput(i: Idea): IdeaInput {
  return {
    title: i.title,
    body: i.body,
    status: i.status === "converted" ? null : i.status,
    potential: i.potential,
    projectId: i.projectId,
    tags: i.tags,
  };
}

function Editor({ idea, onClose }: { idea: Idea; onClose: () => void }) {
  const actions = useIdeaActions();
  const navigate = useNavigate();
  const { data: projects = [] } = useProjects();
  const [form, setForm] = useState<IdeaInput>(() => toInput(idea));
  const [tags, setTags] = useState(idea.tags.join(", "));
  const [taskProject, setTaskProject] = useState<string>(idea.projectId ?? "");
  const [busy, setBusy] = useState(false);
  const converted = idea.status === "converted";

  const set = <K extends keyof IdeaInput>(k: K, v: IdeaInput[K]) =>
    setForm((f) => ({ ...f, [k]: v }));
  const parsedTags = tags
    .split(",")
    .map((t) => t.trim().replace(/^#/, ""))
    .filter(Boolean);
  const dirty = useMemo(
    () =>
      JSON.stringify({ ...toInput(idea), tags: idea.tags }) !==
      JSON.stringify({ ...form, tags: parsedTags }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [form, tags, idea],
  );

  const save = async (e?: FormEvent) => {
    e?.preventDefault();
    if (!form.title.trim()) return;
    setBusy(true);
    const r = await actions.update(idea, { ...form, tags: parsedTags });
    setBusy(false);
    if (r) onClose();
  };

  // Converting uses the saved text: save pending edits first.
  const withSaved = async (fn: (i: Idea) => Promise<unknown>) => {
    setBusy(true);
    let current: Idea | null = idea;
    if (dirty)
      current = await actions.update(idea, { ...form, tags: parsedTags });
    if (current) await fn(current);
    setBusy(false);
  };

  return (
    <Dialog
      open
      wide
      onClose={onClose}
      title={converted ? "Idée réalisée" : "Idée"}
      description={`Notée le ${new Date(idea.createdAt).toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric" })}`}
      footer={
        <>
          <Button
            variant="ghost"
            icon={<Trash2 />}
            className="task-detail__delete"
            onClick={async () => {
              if (await actions.remove(idea)) onClose();
            }}
          >
            Supprimer
          </Button>
          <Button
            icon={<Sparkles />}
            onClick={() => (
              actions.analyse({ ...idea, ...form, tags: parsedTags }),
              onClose()
            )}
          >
            Analyser avec l'IA
          </Button>
          <Button onClick={onClose}>Fermer</Button>
          <Button
            variant="primary"
            disabled={!dirty || busy || !form.title.trim()}
            onClick={() => save()}
          >
            Enregistrer
          </Button>
        </>
      }
    >
      <form className="task-detail idea-detail" onSubmit={save}>
        <input
          className="input task-detail__title"
          value={form.title}
          maxLength={300}
          onChange={(e) => set("title", e.target.value)}
          aria-label="L'idée en une ligne"
          autoFocus
        />
        <textarea
          className="textarea idea-detail__body"
          rows={7}
          value={form.body}
          onChange={(e) => set("body", e.target.value)}
          placeholder="Développez : pour qui, pourquoi, comment, ce qui vous fait hésiter…"
          aria-label="Développement"
        />

        <div className="task-detail__grid">
          {!converted && (
            <div className="field task-detail__wide">
              <span>Où en est-elle</span>
              <div className="segmented" role="radiogroup" aria-label="Statut">
                {PICKABLE_IDEA_STATUSES.map((s) => (
                  <button
                    type="button"
                    key={s}
                    role="radio"
                    aria-checked={form.status === s}
                    className={form.status === s ? "on" : ""}
                    onClick={() => set("status", s)}
                  >
                    {IDEA_STATUS_LABELS[s]}
                  </button>
                ))}
              </div>
            </div>
          )}
          <div className="field">
            <span>Potentiel</span>
            <div className="idea-detail__potential">
              <Potential
                value={form.potential ?? 0}
                onChange={(v) => set("potential", v)}
              />
              <span className="faint">
                {POTENTIAL_LABELS[form.potential ?? 0]}
              </span>
            </div>
          </div>
          <label className="field">
            <span>Projet lié</span>
            <select
              className="select"
              value={form.projectId ?? ""}
              onChange={(e) => set("projectId", e.target.value || null)}
            >
              <option value="">Aucun</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field task-detail__wide">
            <span>Étiquettes</span>
            <input
              className="input"
              placeholder="mobile, client, v2"
              value={tags}
              onChange={(e) => setTags(e.target.value)}
            />
          </label>
        </div>

        {converted ? (
          <div className="idea-converted">
            {idea.convertedKind === "project" ? (
              <FolderPlus />
            ) : (
              <CheckSquare />
            )}
            <div>
              <strong>
                {idea.convertedName
                  ? `Devenue ${idea.convertedKind === "project" ? "le projet" : "la tâche"} « ${idea.convertedName} »`
                  : `Le ${idea.convertedKind === "project" ? "projet" : "tâche"} issu de cette idée a été supprimé`}
              </strong>
            </div>
            {idea.convertedName && idea.convertedKind === "project" && (
              <Button
                size="sm"
                icon={<ArrowRight />}
                onClick={() => (
                  onClose(),
                  navigate(`/projects/${idea.convertedId}`)
                )}
              >
                Ouvrir
              </Button>
            )}
            {idea.convertedName && idea.convertedKind === "task" && (
              <Button
                size="sm"
                icon={<ArrowRight />}
                onClick={() => (
                  onClose(),
                  useUi.getState().setOpenTask(idea.convertedId)
                )}
              >
                Voir la tâche
              </Button>
            )}
          </div>
        ) : (
          <div className="idea-convert">
            <div className="idea-convert__head">
              <strong>Passer à l'action</strong>
              <span className="faint">
                L'idée reste dans la boîte, marquée comme réalisée, avec un lien
                vers ce qu'elle est devenue.
              </span>
            </div>
            <div className="idea-convert__row">
              <Button
                icon={<FolderPlus />}
                disabled={busy || !form.title.trim()}
                onClick={() =>
                  withSaved(
                    async (i) => (await actions.toProject(i)) && onClose(),
                  )
                }
              >
                En faire un projet…
              </Button>
              <span className="idea-convert__or faint">ou</span>
              <select
                className="select"
                value={taskProject}
                onChange={(e) => setTaskProject(e.target.value)}
                aria-label="Projet de la tâche"
              >
                <option value="">Tâche personnelle</option>
                {projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    Tâche dans {p.name}
                  </option>
                ))}
              </select>
              <Button
                icon={<CheckSquare />}
                disabled={busy || !form.title.trim()}
                onClick={() =>
                  withSaved(
                    async (i) =>
                      (await actions.toTask(i, taskProject || null)) &&
                      onClose(),
                  )
                }
              >
                En faire une tâche
              </Button>
            </div>
          </div>
        )}
      </form>
    </Dialog>
  );
}
