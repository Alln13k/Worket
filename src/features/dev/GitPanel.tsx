import { useQuery } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowDown,
  ArrowUp,
  ExternalLink,
  GitBranch,
  RefreshCw,
} from "lucide-react";
import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { ipc } from "@/lib/ipc";
import { relativeTime } from "@/lib/format";
import type { GitChange } from "@/lib/types";

const CHANGE_LABEL: Record<GitChange["kind"], string> = {
  added: "Ajouté",
  modified: "Modifié",
  deleted: "Supprimé",
  renamed: "Renommé",
  untracked: "Nouveau",
  conflict: "Conflit",
};

/** Turns a remote into a web page address, when there is an obvious one. */
export function remoteWebUrl(remote: string): string | null {
  const ssh = /^git@([^:]+):(.+?)(\.git)?$/.exec(remote);
  if (ssh) return `https://${ssh[1]}/${ssh[2]}`;
  if (/^https?:\/\//.test(remote)) return remote.replace(/\.git$/, "");
  return null;
}

/** Read-only view of the repository: Worket never commits, pulls or resets. */
export function GitPanel({ projectId }: { projectId: string }) {
  const { data, isFetching, refetch, error } = useQuery({
    queryKey: ["git", projectId],
    queryFn: () => ipc.gitInfo(projectId),
  });

  if (error) return <p className="faint">Lecture du dépôt impossible.</p>;
  if (!data) return <div className="spinner" />;
  if (!data.gitFound)
    return (
      <EmptyState icon={<GitBranch />} title="Git introuvable">
        Installez Git pour voir l'état du dépôt ici.
      </EmptyState>
    );
  if (!data.isRepo)
    return (
      <EmptyState icon={<GitBranch />} title="Pas un dépôt Git">
        Ce dossier n'est pas suivi par Git.
      </EmptyState>
    );

  const web = data.remote ? remoteWebUrl(data.remote) : null;
  const staged = data.changes.filter((c) => c.staged);
  const unstaged = data.changes.filter((c) => !c.staged);

  return (
    <div className="git-panel">
      <div className="git-head">
        <div className="git-branch">
          <GitBranch />
          <strong>{data.branch ?? "HEAD détachée"}</strong>
          {data.upstream && <span className="faint">→ {data.upstream}</span>}
          {data.ahead > 0 && (
            <span className="tag" title="Commits locaux pas encore poussés">
              <ArrowUp /> {data.ahead}
            </span>
          )}
          {data.behind > 0 && (
            <span className="tag" title="Commits distants pas encore récupérés">
              <ArrowDown /> {data.behind}
            </span>
          )}
        </div>
        <Button
          size="sm"
          variant="ghost"
          icon={<RefreshCw className={isFetching ? "spin" : ""} />}
          onClick={() => refetch()}
        >
          Actualiser
        </Button>
      </div>
      {web && (
        <button
          className="git-remote"
          onClick={() => openUrl(web).catch(() => {})}
        >
          <ExternalLink />
          <span className="truncate mono">{data.remote}</span>
        </button>
      )}
      <p className="faint git-note">
        Lecture seule : Worket ne fait jamais de commit, pull, reset ni
        checkout.
      </p>

      <h4>
        Modifications <span className="faint">· {data.changes.length}</span>
      </h4>
      {data.changes.length === 0 ? (
        <p className="faint">Rien à valider, l'arbre de travail est propre.</p>
      ) : (
        <ul className="git-changes">
          {[...staged, ...unstaged].slice(0, 200).map((c) => (
            <li key={`${c.staged}-${c.path}`}>
              <span className={`git-kind git-kind--${c.kind}`}>
                {CHANGE_LABEL[c.kind]}
              </span>
              <span className="mono truncate">{c.path}</span>
              {c.staged && <span className="faint">indexé</span>}
            </li>
          ))}
        </ul>
      )}

      <h4>Derniers commits</h4>
      <ul className="git-commits">
        {data.commits.map((c) => (
          <li key={c.hash} title={c.hash}>
            <code className="faint">{c.short}</code>
            <span className="truncate">{c.subject}</span>
            <span className="faint git-commits__meta">
              {c.author} · {relativeTime(c.date)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
