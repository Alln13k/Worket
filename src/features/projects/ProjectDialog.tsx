import { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { FolderOpen } from "lucide-react";
import { Dialog } from "@/components/Dialog";
import { Button } from "@/components/Button";
import { ipc } from "@/lib/ipc";
import { useInvalidateProject, qk } from "@/lib/queries";
import { useQuery } from "@tanstack/react-query";
import { fileName, STATUS_LABELS } from "@/lib/format";
import type { AppError, Project, ProjectStatus } from "@/lib/types";
import { toast } from "@/app/store";

const COLORS = [
  "#2b7786",
  "#e2802a",
  "#7a68d8",
  "#3d8a5f",
  "#c2413a",
  "#4a6fd1",
  "#b0803a",
  "#5d6b7e",
];
const ICONS = [
  "🌅",
  "🚀",
  "🎨",
  "🎧",
  "📚",
  "🧪",
  "🛠️",
  "🎮",
  "📝",
  "🌱",
  "💡",
  "🎬",
];

interface Props {
  open: boolean;
  onClose: () => void;
  project?: Project;
  onSaved?: (p: Project) => void;
}

export function ProjectDialog({ open, onClose, project, onSaved }: Props) {
  const editing = !!project;
  const invalidate = useInvalidateProject();
  const { data: categories = [] } = useQuery({
    queryKey: qk.categories,
    queryFn: ipc.projectCategories,
    enabled: open,
  });
  const [rootPath, setRootPath] = useState("");
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [icon, setIcon] = useState("");
  const [color, setColor] = useState(COLORS[0]);
  const [category, setCategory] = useState("");
  const [status, setStatus] = useState<ProjectStatus>("active");
  const [tags, setTags] = useState("");
  const [objectives, setObjectives] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setRootPath(project?.rootPath ?? "");
    setName(project?.name ?? "");
    setDescription(project?.description ?? "");
    setIcon(project?.icon ?? "");
    setColor(
      project?.color ?? COLORS[Math.floor(Math.random() * COLORS.length)],
    );
    setCategory(project?.category ?? "");
    setStatus(project?.status ?? "active");
    setTags(project?.tags.join(", ") ?? "");
    setObjectives("");
    setError(null);
  }, [open, project]);

  async function pickFolder() {
    const dir = await openDialog({
      directory: true,
      title: "Dossier du projet",
      defaultPath: rootPath || undefined,
    });
    if (typeof dir === "string") {
      setRootPath(dir);
      if (!name.trim()) setName(fileName(dir));
    }
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    const input = {
      name,
      description,
      icon,
      color,
      category,
      rootPath,
      status,
      tags: tags
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean),
    };
    try {
      const saved = editing
        ? await ipc.projectUpdate(project!.id, input)
        : await ipc.projectCreate(input);
      if (!editing) {
        for (const line of objectives
          .split("\n")
          .map((l) => l.trim())
          .filter(Boolean)) {
          await ipc.objectiveAdd(saved.id, line);
        }
      }
      invalidate(saved.id);
      toast.success(
        editing ? "Projet enregistré" : `« ${saved.name} » est prêt`,
      );
      onClose();
      onSaved?.(saved);
    } catch (err) {
      setError((err as AppError).message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      open={open}
      onClose={onClose}
      wide
      title={editing ? "Modifier le projet" : "Nouveau projet"}
      description={
        editing
          ? undefined
          : "Reliez un dossier existant. Vos fichiers restent où ils sont."
      }
    >
      <form className="project-form" onSubmit={submit}>
        <label className="field">
          <span>Dossier</span>
          <div className="folder-pick">
            <input
              className="input mono"
              value={rootPath}
              onChange={(e) => setRootPath(e.target.value)}
              placeholder="C:\Users\vous\Projets\mon-projet"
              spellCheck={false}
            />
            <Button icon={<FolderOpen />} onClick={pickFolder}>
              Choisir
            </Button>
          </div>
        </label>

        <div className="project-form__identity">
          <label className="field">
            <span>Nom</span>
            <input
              className="input"
              value={name}
              onChange={(e) => setName(e.target.value)}
              maxLength={120}
              autoFocus
            />
          </label>
          <label className="field">
            <span>Catégorie</span>
            <input
              className="input"
              value={category}
              onChange={(e) => setCategory(e.target.value)}
              list="categories"
              placeholder="Code, Musique, Écriture…"
            />
            <datalist id="categories">
              {categories.map((c) => (
                <option key={c} value={c} />
              ))}
            </datalist>
          </label>
        </div>

        <label className="field">
          <span>Description</span>
          <textarea
            className="textarea"
            rows={2}
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="En une ou deux phrases, de quoi s'agit-il ?"
          />
        </label>

        <div className="project-form__identity">
          <div className="field">
            <span>Icône</span>
            <div className="swatches">
              <input
                className="input emoji-input"
                value={icon}
                onChange={(e) =>
                  setIcon([...e.target.value].slice(-2).join(""))
                }
                aria-label="Emoji du projet"
                placeholder="Aa"
              />
              {ICONS.map((i) => (
                <button
                  type="button"
                  key={i}
                  className={`swatch-emoji ${icon === i ? "on" : ""}`}
                  onClick={() => setIcon(i)}
                >
                  {i}
                </button>
              ))}
            </div>
          </div>
          <div className="field">
            <span>Couleur</span>
            <div className="swatches">
              {COLORS.map((c) => (
                <button
                  type="button"
                  key={c}
                  aria-label={`Couleur ${c}`}
                  className={`swatch ${color === c ? "on" : ""}`}
                  style={{ background: c }}
                  onClick={() => setColor(c)}
                />
              ))}
            </div>
          </div>
        </div>

        <div className="project-form__identity">
          <div className="field">
            <span>Statut</span>
            <div className="status-choice" role="radiogroup">
              {(Object.keys(STATUS_LABELS) as ProjectStatus[]).map((s) => (
                <button
                  type="button"
                  role="radio"
                  aria-checked={status === s}
                  key={s}
                  className={`pill pill--${s} ${status === s ? "on" : ""}`}
                  onClick={() => setStatus(s)}
                >
                  <span className="pill__dot" />
                  {STATUS_LABELS[s]}
                </button>
              ))}
            </div>
          </div>
          <label className="field">
            <span>Étiquettes</span>
            <input
              className="input"
              value={tags}
              onChange={(e) => setTags(e.target.value)}
              placeholder="rust, design, client"
            />
            <small>Séparées par des virgules</small>
          </label>
        </div>

        {!editing && (
          <label className="field">
            <span>Objectifs</span>
            <textarea
              className="textarea"
              rows={3}
              value={objectives}
              onChange={(e) => setObjectives(e.target.value)}
              placeholder={
                "Un objectif par ligne\nPar exemple : Publier une première version"
              }
            />
          </label>
        )}

        {error && <p className="form-error">{error}</p>}

        <div className="dialog__foot">
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button
            variant="primary"
            type="submit"
            disabled={busy || !name.trim() || !rootPath.trim()}
          >
            {editing ? "Enregistrer" : "Créer le projet"}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
