import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ChevronRight,
  Clipboard,
  Code2,
  Copy,
  ExternalLink,
  File,
  FilePlus,
  Folder,
  FolderOpen,
  FolderPlus,
  FolderSearch,
  Pencil,
  RefreshCw,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk } from "@/lib/queries";
import { dirName, fileName } from "@/lib/format";
import { IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { useMenu, type MenuEntry } from "@/components/Menu";
import type { AppError, FsEntry, Project } from "@/lib/types";
import { confirm, toast } from "@/app/store";
import { FilePreview } from "./FilePreview";
import { useOpenIn } from "./useOpenIn";

type Draft = { parent: string; kind: "file" | "dir" } | { rename: string };

const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);

export function FilesTab({
  project,
  initialFile,
}: {
  project: Project;
  initialFile?: string | null;
}) {
  const qc = useQueryClient();
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [selected, setSelected] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [query, setQuery] = useState("");
  const [inContent, setInContent] = useState(false);
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const menu = useMenu();
  const { apps, openIn, openDefault } = useOpenIn(project.id);
  const pid = project.id;

  // Deep link (?file=…): select it and expand its parents.
  useEffect(() => {
    if (!initialFile) return;
    setSelected(initialFile);
    const parts = initialFile.split("/");
    setExpanded((prev) => {
      const next = new Set(prev);
      for (let i = 1; i < parts.length; i++)
        next.add(parts.slice(0, i).join("/"));
      return next;
    });
  }, [initialFile]);

  const refresh = () => qc.invalidateQueries({ queryKey: ["fs", pid] });
  const run = async (fn: () => Promise<unknown>, ok?: string) => {
    try {
      await fn();
      refresh();
      if (ok) toast.success(ok);
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  const toggle = (rel: string) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(rel)) next.delete(rel);
      else next.add(rel);
      return next;
    });

  const move = (from: string, toDir: string) => {
    if (
      from === toDir ||
      dirName(from) === toDir ||
      toDir.startsWith(from + "/")
    )
      return;
    run(async () => {
      const e = await ipc.fsMove(pid, from, toDir);
      if (selected === from) setSelected(e.relPath);
    });
  };

  const remove = async (e: FsEntry) => {
    const ok = await confirm({
      title: `Mettre « ${e.name} » à la corbeille ?`,
      message: e.isDir
        ? "Le dossier et tout son contenu iront dans la Corbeille de Windows. Vous pourrez les restaurer depuis la Corbeille."
        : "Le fichier ira dans la Corbeille de Windows. Vous pourrez le restaurer depuis la Corbeille.",
      confirmLabel: "Mettre à la corbeille",
      danger: true,
    });
    if (!ok) return;
    run(async () => {
      await ipc.fsDelete(pid, e.relPath);
      if (selected?.startsWith(e.relPath)) setSelected(null);
    }, "Envoyé à la corbeille");
  };

  const items = (e: FsEntry): MenuEntry[] => [
    ...(e.isDir
      ? [
          {
            label: "Nouveau fichier",
            icon: <FilePlus />,
            onSelect: () => (
              setExpanded((s) => new Set(s).add(e.relPath)),
              setDraft({ parent: e.relPath, kind: "file" })
            ),
          },
          {
            label: "Nouveau dossier",
            icon: <FolderPlus />,
            onSelect: () => (
              setExpanded((s) => new Set(s).add(e.relPath)),
              setDraft({ parent: e.relPath, kind: "dir" })
            ),
          },
          "separator" as const,
        ]
      : [
          {
            label: "Ouvrir",
            icon: <ExternalLink />,
            onSelect: () => openDefault(e.relPath),
          },
        ]),
    ...apps.map((a) => ({
      label: `Ouvrir dans ${a.name}`,
      icon: <Code2 />,
      onSelect: () => openIn(a, e.relPath),
    })),
    "separator",
    {
      label: "Renommer",
      icon: <Pencil />,
      onSelect: () => setDraft({ rename: e.relPath }),
    },
    {
      label: "Dupliquer",
      icon: <Copy />,
      onSelect: () => run(() => ipc.fsCopy(pid, e.relPath, dirName(e.relPath))),
    },
    {
      label: "Copier le chemin",
      icon: <Clipboard />,
      onSelect: () =>
        navigator.clipboard
          .writeText(e.relPath)
          .then(() => toast.success("Chemin copié")),
    },
    {
      label: "Afficher dans l'Explorateur",
      icon: <FolderSearch />,
      onSelect: () => run(() => ipc.revealInExplorer(pid, e.relPath)),
    },
    "separator",
    {
      label: "Mettre à la corbeille",
      icon: <Trash2 />,
      danger: true,
      onSelect: () => remove(e),
    },
  ];

  const commitDraft = (value: string) => {
    const d = draft;
    setDraft(null);
    const name = value.trim();
    if (!d || !name) return;
    if ("rename" in d) {
      if (name === fileName(d.rename)) return;
      run(async () => {
        const e = await ipc.fsRename(pid, d.rename, name);
        if (selected === d.rename) setSelected(e.relPath);
      });
    } else {
      run(async () => {
        const e =
          d.kind === "file"
            ? await ipc.fsCreateFile(pid, join(d.parent, name))
            : await ipc.fsCreateDir(pid, join(d.parent, name));
        if (!e.isDir) setSelected(e.relPath);
      });
    }
  };

  const treeProps: TreeProps = {
    projectId: pid,
    expanded,
    selected,
    draft,
    dropTarget,
    onToggle: toggle,
    onSelect: setSelected,
    onMenu: (ev, e) => menu.open(ev, items(e)),
    onCommitDraft: commitDraft,
    onCancelDraft: () => setDraft(null),
    onDrop: move,
    setDropTarget,
    onOpen: (e) => openDefault(e.relPath),
  };

  return (
    <div className="files">
      <div className="files__side glass glass--thin">
        <div className="files__toolbar">
          <label className="search-field search-field--sm">
            <Search />
            <input
              className="input--bare"
              placeholder="Chercher un fichier"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => e.key === "Escape" && setQuery("")}
            />
            {query && (
              <IconButton
                size="sm"
                label="Effacer"
                onClick={() => setQuery("")}
              >
                <X />
              </IconButton>
            )}
          </label>
          <IconButton
            label="Nouveau fichier"
            onClick={() => setDraft({ parent: "", kind: "file" })}
          >
            <FilePlus />
          </IconButton>
          <IconButton
            label="Nouveau dossier"
            onClick={() => setDraft({ parent: "", kind: "dir" })}
          >
            <FolderPlus />
          </IconButton>
          <IconButton label="Actualiser" onClick={refresh}>
            <RefreshCw />
          </IconButton>
        </div>
        {query.trim() ? (
          <SearchResults
            projectId={pid}
            query={query}
            inContent={inContent}
            setInContent={setInContent}
            onPick={(p) => setSelected(p)}
            selected={selected}
          />
        ) : (
          <div
            className={`tree ${dropTarget === "" ? "tree--drop" : ""}`}
            role="tree"
            aria-label="Fichiers du projet"
            onDragOver={(e) => {
              if (e.target === e.currentTarget) {
                e.preventDefault();
                setDropTarget("");
              }
            }}
            onDragLeave={(e) =>
              e.target === e.currentTarget && setDropTarget(null)
            }
            onDrop={(e) => {
              if (e.target !== e.currentTarget) return;
              e.preventDefault();
              setDropTarget(null);
              const from = e.dataTransfer.getData("text/x-worket-path");
              if (from) move(from, "");
            }}
          >
            <TreeDir rel="" depth={0} {...treeProps} />
          </div>
        )}
      </div>
      <div className="files__main glass glass--thin">
        {selected ? (
          <FilePreview projectId={pid} relPath={selected} />
        ) : (
          <EmptyState icon={<File />} title="Choisissez un fichier">
            Un aperçu s'affiche ici. Double-cliquez pour ouvrir avec
            l'application habituelle, clic droit pour plus d'actions.
          </EmptyState>
        )}
      </div>
      {menu.element}
    </div>
  );
}

interface TreeProps {
  projectId: string;
  expanded: Set<string>;
  selected: string | null;
  draft: Draft | null;
  dropTarget: string | null;
  onToggle: (rel: string) => void;
  onSelect: (rel: string) => void;
  onMenu: (ev: React.MouseEvent, e: FsEntry) => void;
  onCommitDraft: (v: string) => void;
  onCancelDraft: () => void;
  onDrop: (from: string, toDir: string) => void;
  setDropTarget: (rel: string | null) => void;
  onOpen: (e: FsEntry) => void;
}

function TreeDir({
  rel,
  depth,
  ...p
}: TreeProps & { rel: string; depth: number }) {
  const {
    data: entries,
    error,
    isLoading,
  } = useQuery({
    queryKey: qk.fs(p.projectId, rel),
    queryFn: () => ipc.fsList(p.projectId, rel),
  });
  const creating =
    p.draft && "parent" in p.draft && p.draft.parent === rel ? p.draft : null;
  if (isLoading)
    return (
      <div className="tree__loading" style={{ paddingLeft: 12 + depth * 16 }}>
        <div className="spinner" />
      </div>
    );
  if (error)
    return (
      <div
        className="tree__error faint"
        style={{ paddingLeft: 12 + depth * 16 }}
      >
        {(error as unknown as AppError).message}
      </div>
    );
  return (
    <>
      {creating && (
        <InlineName
          depth={depth}
          icon={creating.kind === "dir" ? <Folder /> : <File />}
          initial=""
          onCommit={p.onCommitDraft}
          onCancel={p.onCancelDraft}
        />
      )}
      {entries?.length === 0 && !creating && depth === 0 && (
        <p className="faint tree__empty">Ce dossier est vide.</p>
      )}
      {entries?.map((e) =>
        p.draft && "rename" in p.draft && p.draft.rename === e.relPath ? (
          <InlineName
            key={e.relPath}
            depth={depth}
            icon={e.isDir ? <Folder /> : <File />}
            initial={e.name}
            onCommit={p.onCommitDraft}
            onCancel={p.onCancelDraft}
          />
        ) : (
          <TreeEntry key={e.relPath} entry={e} depth={depth} {...p} />
        ),
      )}
    </>
  );
}

function TreeEntry({
  entry: e,
  depth,
  ...p
}: TreeProps & { entry: FsEntry; depth: number }) {
  const open = p.expanded.has(e.relPath);
  return (
    <>
      <div
        role="treeitem"
        aria-expanded={e.isDir ? open : undefined}
        aria-selected={p.selected === e.relPath}
        tabIndex={0}
        draggable
        className={`tree__row ${p.selected === e.relPath ? "tree__row--selected" : ""} ${p.dropTarget === e.relPath ? "tree__row--drop" : ""}`}
        style={{ paddingLeft: 8 + depth * 16 }}
        onClick={() =>
          e.isDir ? p.onToggle(e.relPath) : p.onSelect(e.relPath)
        }
        onDoubleClick={() => !e.isDir && p.onOpen(e)}
        onKeyDown={(k) => {
          if (k.key === "Enter") e.isDir ? p.onToggle(e.relPath) : p.onOpen(e);
          if (k.key === "F2") p.onMenu(k as unknown as React.MouseEvent, e);
        }}
        onContextMenu={(ev) => {
          ev.preventDefault();
          p.onMenu(ev, e);
        }}
        onDragStart={(ev) => {
          ev.dataTransfer.setData("text/x-worket-path", e.relPath);
          ev.dataTransfer.effectAllowed = "move";
        }}
        onDragOver={(ev) => {
          if (!e.isDir) return;
          ev.preventDefault();
          ev.stopPropagation();
          p.setDropTarget(e.relPath);
        }}
        onDragLeave={() => p.setDropTarget(null)}
        onDrop={(ev) => {
          if (!e.isDir) return;
          ev.preventDefault();
          ev.stopPropagation();
          p.setDropTarget(null);
          const from = ev.dataTransfer.getData("text/x-worket-path");
          if (from) p.onDrop(from, e.relPath);
        }}
      >
        {e.isDir ? (
          <ChevronRight className={`tree__chev ${open ? "open" : ""}`} />
        ) : (
          <span className="tree__chev-space" />
        )}
        {e.isDir ? (
          open ? (
            <FolderOpen className="tree__icon tree__icon--dir" />
          ) : (
            <Folder className="tree__icon tree__icon--dir" />
          )
        ) : (
          <File className="tree__icon" />
        )}
        <span className="truncate">{e.name}</span>
      </div>
      {e.isDir && open && <TreeDir rel={e.relPath} depth={depth + 1} {...p} />}
    </>
  );
}

function InlineName({
  depth,
  icon,
  initial,
  onCommit,
  onCancel,
}: {
  depth: number;
  icon: React.ReactNode;
  initial: string;
  onCommit: (v: string) => void;
  onCancel: () => void;
}) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.focus();
    const dot = initial.lastIndexOf(".");
    el.setSelectionRange(0, dot > 0 ? dot : initial.length);
  }, [initial]);
  return (
    <div
      className="tree__row tree__row--edit"
      style={{ paddingLeft: 8 + depth * 16 }}
    >
      <span className="tree__chev-space" />
      {icon}
      <input
        ref={ref}
        className="input tree__input"
        defaultValue={initial}
        aria-label="Nom"
        onKeyDown={(e) => {
          if (e.key === "Enter") onCommit(e.currentTarget.value);
          if (e.key === "Escape") onCancel();
        }}
        onBlur={(e) => onCommit(e.currentTarget.value)}
      />
    </div>
  );
}

function SearchResults({
  projectId,
  query,
  inContent,
  setInContent,
  onPick,
  selected,
}: {
  projectId: string;
  query: string;
  inContent: boolean;
  setInContent: (v: boolean) => void;
  onPick: (p: string) => void;
  selected: string | null;
}) {
  const [debounced, setDebounced] = useState(query);
  useEffect(() => {
    const t = setTimeout(() => setDebounced(query), 220);
    return () => clearTimeout(t);
  }, [query]);
  const { data: hits = [], isFetching } = useQuery({
    queryKey: ["fs-search", projectId, debounced, inContent],
    queryFn: () => ipc.fsSearch(projectId, debounced, inContent),
  });
  const files = useMemo(() => hits.filter((h) => !h.isDir), [hits]);
  return (
    <div className="search-results">
      <label className="check-row search-results__opt">
        <input
          type="checkbox"
          className="switch"
          checked={inContent}
          onChange={(e) => setInContent(e.target.checked)}
        />
        <span>Chercher aussi dans le contenu</span>
        {isFetching && <span className="spinner" />}
      </label>
      {files.length === 0 && !isFetching && (
        <p className="faint tree__empty">Aucun fichier ne correspond.</p>
      )}
      {files.map((h) => (
        <button
          key={h.relPath + (h.line ?? "")}
          className={`search-hit ${selected === h.relPath ? "search-hit--selected" : ""}`}
          onClick={() => onPick(h.relPath)}
        >
          <span className="search-hit__name truncate">{h.name}</span>
          <span className="search-hit__path mono truncate">
            {dirName(h.relPath) || "racine"}
          </span>
          {h.snippet && (
            <span className="search-hit__snippet truncate">
              {h.line}: {h.snippet}
            </span>
          )}
        </button>
      ))}
    </div>
  );
}
