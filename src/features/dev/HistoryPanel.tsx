import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import { runDuration } from "@/lib/devenv";
import { formatDuration, relativeTime } from "@/lib/format";
import type { ProcessRun } from "@/lib/types";
import { RunStatus } from "./Console";

const FILTERS = [
  { key: null, label: "Tout" },
  { key: "build", label: "Builds" },
  { key: "test", label: "Tests" },
  { key: "dev", label: "Serveurs" },
] as const;

/** Past runs; builds keep their duration, exit code and output folder. */
export function HistoryPanel({
  projectId,
  selected,
  onSelect,
}: {
  projectId: string;
  selected: string | null;
  onSelect: (run: ProcessRun) => void;
}) {
  const [kind, setKind] = useState<string | null>(null);
  const { data: runs = [] } = useQuery({
    queryKey: ["runs", projectId, kind],
    queryFn: () => ipc.runHistory(projectId, kind, 60),
  });
  const builds = runs.filter((r) => r.kind === "build" && r.endedAt);
  const ok = builds.filter((r) => r.status === "exited");
  const last = ok[0];

  return (
    <div className="dev-history">
      <div className="segmented" role="tablist">
        {FILTERS.map((f) => (
          <button
            key={f.label}
            className={kind === f.key ? "on" : ""}
            onClick={() => setKind(f.key)}
          >
            {f.label}
          </button>
        ))}
      </div>
      {kind === "build" && builds.length > 0 && (
        <p className="faint">
          {ok.length} build{ok.length > 1 ? "s" : ""} réussi
          {ok.length > 1 ? "s" : ""} sur {builds.length}
          {last
            ? ` · dernier réussi ${relativeTime(last.endedAt!)} en ${formatDuration(runDuration(last)) || "moins d'une minute"}`
            : ""}
          .
        </p>
      )}
      {runs.length === 0 ? (
        <p className="faint">
          Rien n'a encore été lancé depuis Worket pour ce projet.
        </p>
      ) : (
        <div className="row-list">
          {runs.map((r) => (
            <button
              key={r.id}
              className={`row run-row ${selected === r.id ? "row--selected" : ""}`}
              onClick={() => onSelect(r)}
            >
              <RunStatus run={r} />
              <div className="row__main">
                <div className="row__title truncate">{r.name}</div>
                <div className="row__sub mono truncate">{r.command}</div>
              </div>
              <span className="faint run-row__meta">
                {r.endedAt
                  ? formatDuration(runDuration(r)) || "< 1 min"
                  : "en cours"}{" "}
                · {relativeTime(r.startedAt)}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
