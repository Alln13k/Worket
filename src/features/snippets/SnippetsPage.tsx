import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Code2, Copy, Pencil, Plus, Search, Trash2 } from "lucide-react";
import { Button, IconButton } from "@/components/Button";
import { Dialog } from "@/components/Dialog";
import { EmptyState } from "@/components/EmptyState";
import { ipc } from "@/lib/ipc";
import { useProjects } from "@/lib/queries";
import type { AppError, Snippet, SnippetInput } from "@/lib/types";
import { confirm, toast } from "@/app/store";

const EMPTY: SnippetInput = {
  title: "",
  language: "",
  body: "",
  description: "",
  projectId: null,
};

/** Reusable code, commands and text. Copied on demand, never executed. */
export function SnippetsPage() {
  const [q, setQ] = useState("");
  const [debounced, setDebounced] = useState("");
  const [editing, setEditing] = useState<Snippet | "new" | null>(null);
  const qc = useQueryClient();
  useEffect(() => {
    const t = setTimeout(() => setDebounced(q), 150);
    return () => clearTimeout(t);
  }, [q]);
  const { data: snippets = [], isLoading } = useQuery({
    queryKey: ["snippets", debounced],
    queryFn: () => ipc.snippetList(null, debounced),
  });
  const refresh = () => qc.invalidateQueries({ queryKey: ["snippets"] });

  const copy = async (s: Snippet) => {
    try {
      await navigator.clipboard.writeText(s.body);
      ipc.snippetUsed(s.id).then(refresh, () => {});
      toast.success("Copié dans le presse-papiers");
    } catch {
      toast.error("Copie impossible");
    }
  };
  const remove = async (s: Snippet) => {
    const ok = await confirm({
      title: `Supprimer « ${s.title} » ?`,
      message: "Le snippet sera définitivement supprimé de Worket.",
      confirmLabel: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    ipc
      .snippetDelete(s.id)
      .then(refresh)
      .catch((e) => toast.error(e as AppError));
  };

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>Snippets</h1>
          <p>
            Vos bouts de code, commandes et textes réutilisables. Worket les
            copie, il ne les exécute jamais.
          </p>
        </div>
        <Button
          variant="primary"
          icon={<Plus />}
          onClick={() => setEditing("new")}
        >
          Nouveau snippet
        </Button>
      </div>
      <label className="search-field snippets-search">
        <Search />
        <input
          className="input--bare"
          placeholder="Chercher par titre, contenu ou langage"
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
      </label>

      {isLoading ? (
        <div className="spinner spinner--page" />
      ) : snippets.length === 0 ? (
        <section className="panel glass">
          <EmptyState
            icon={<Code2 />}
            title={q ? "Aucun résultat" : "Aucun snippet pour l'instant"}
            action={
              !q && (
                <Button icon={<Plus />} onClick={() => setEditing("new")}>
                  Créer un snippet
                </Button>
              )
            }
          >
            {q
              ? "Essayez un autre mot."
              : "Gardez ici les commandes et morceaux de code que vous retapez souvent."}
          </EmptyState>
        </section>
      ) : (
        <div className="snippet-grid">
          {snippets.map((s) => (
            <article key={s.id} className="snippet glass">
              <header className="snippet__head">
                <div className="snippet__title">
                  <strong className="truncate">{s.title}</strong>
                  <span className="snippet__meta">
                    {s.language && <span className="tag">{s.language}</span>}
                    <span className="faint">
                      {s.projectName ?? "Tous les projets"}
                    </span>
                  </span>
                </div>
                <IconButton label="Copier" onClick={() => copy(s)}>
                  <Copy />
                </IconButton>
                <IconButton label="Modifier" onClick={() => setEditing(s)}>
                  <Pencil />
                </IconButton>
                <IconButton label="Supprimer" onClick={() => remove(s)}>
                  <Trash2 />
                </IconButton>
              </header>
              {s.description && (
                <p className="faint snippet__desc">{s.description}</p>
              )}
              <pre className="snippet__body">{s.body}</pre>
            </article>
          ))}
        </div>
      )}

      <SnippetDialog
        snippet={editing}
        onClose={() => setEditing(null)}
        onSaved={() => {
          setEditing(null);
          refresh();
        }}
      />
    </div>
  );
}

function SnippetDialog({
  snippet,
  onClose,
  onSaved,
}: {
  snippet: Snippet | "new" | null;
  onClose: () => void;
  onSaved: () => void;
}) {
  const [form, setForm] = useState<SnippetInput>(EMPTY);
  const [busy, setBusy] = useState(false);
  const { data: projects = [] } = useProjects();
  useEffect(() => {
    if (!snippet) return;
    setBusy(false);
    setForm(
      snippet === "new"
        ? EMPTY
        : {
            title: snippet.title,
            language: snippet.language,
            body: snippet.body,
            description: snippet.description,
            projectId: snippet.projectId,
          },
    );
  }, [snippet]);
  if (!snippet) return null;
  const set = (patch: Partial<SnippetInput>) =>
    setForm((f) => ({ ...f, ...patch }));
  const save = async () => {
    setBusy(true);
    try {
      await ipc.snippetSave(snippet === "new" ? null : snippet.id, form);
      toast.success("Snippet enregistré");
      onSaved();
    } catch (e) {
      toast.error(e as AppError);
      setBusy(false);
    }
  };
  return (
    <Dialog
      open
      wide
      onClose={onClose}
      title={snippet === "new" ? "Nouveau snippet" : "Modifier le snippet"}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button
            variant="primary"
            disabled={busy || !form.title.trim() || !form.body.trim()}
            onClick={save}
          >
            Enregistrer
          </Button>
        </>
      }
    >
      <div className="snippet-form">
        <label className="field">
          <span>Titre</span>
          <input
            className="input"
            autoFocus
            value={form.title}
            placeholder="Nettoyer les images Docker"
            onChange={(e) => set({ title: e.target.value })}
          />
        </label>
        <div className="snippet-form__row">
          <label className="field">
            <span>Langage</span>
            <input
              className="input"
              value={form.language}
              placeholder="bash, ts, sql…"
              onChange={(e) => set({ language: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Projet</span>
            <select
              className="select"
              value={form.projectId ?? ""}
              onChange={(e) => set({ projectId: e.target.value || null })}
            >
              <option value="">Tous les projets</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          </label>
        </div>
        <label className="field">
          <span>Contenu</span>
          <textarea
            className="input mono snippet-form__body"
            value={form.body}
            spellCheck={false}
            onChange={(e) => set({ body: e.target.value })}
          />
        </label>
        <label className="field">
          <span>Note (facultatif)</span>
          <input
            className="input"
            value={form.description}
            placeholder="Quand l'utiliser, ce qu'il faut adapter"
            onChange={(e) => set({ description: e.target.value })}
          />
        </label>
      </div>
    </Dialog>
  );
}
