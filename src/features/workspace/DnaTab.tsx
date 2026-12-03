import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import { qk } from "@/lib/queries";
import { relativeTime } from "@/lib/format";
import type { AppError, DnaSection } from "@/lib/types";
import { toast } from "@/app/store";

/** Project DNA: the project's memory, written by the user. Never generated. */
export function DnaTab({ projectId }: { projectId: string }) {
  const { data: sections = [] } = useQuery({
    queryKey: qk.dna(projectId),
    queryFn: () => ipc.dnaGet(projectId),
  });
  const filled = sections.filter((s) => s.body.trim()).length;
  return (
    <div className="dna">
      <p className="dna__intro muted">
        Le DNA garde ce qui ne se voit pas dans les fichiers : pourquoi ce
        projet existe, les choix faits et ceux abandonnés. Écrit par vous, pour
        vous dans six mois.{" "}
        {sections.length > 0 &&
          `${filled} section${filled > 1 ? "s" : ""} sur ${sections.length} remplie${filled > 1 ? "s" : ""}.`}
      </p>
      <div className="dna__grid">
        {sections.map((s) => (
          <DnaField key={s.key} projectId={projectId} section={s} />
        ))}
      </div>
    </div>
  );
}

function DnaField({
  projectId,
  section,
}: {
  projectId: string;
  section: DnaSection;
}) {
  const qc = useQueryClient();
  const [body, setBody] = useState(section.body);
  const [saved, setSaved] = useState(section.updatedAt);
  const latest = useRef(body);
  const persisted = useRef(section.body);
  latest.current = body;

  useEffect(() => {
    if (body === persisted.current) return;
    const t = setTimeout(async () => {
      try {
        const value = latest.current;
        const s = await ipc.dnaSave(projectId, section.key, value);
        persisted.current = value;
        setSaved(s.updatedAt);
        qc.invalidateQueries({ queryKey: qk.activity(projectId) });
      } catch (e) {
        toast.error(e as AppError);
      }
    }, 800);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [body]);

  useEffect(
    () => () => {
      if (latest.current !== persisted.current)
        ipc.dnaSave(projectId, section.key, latest.current).catch(() => {});
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  return (
    <label
      className={`dna-field glass glass--thin ${body.trim() ? "" : "dna-field--empty"}`}
    >
      <span className="dna-field__title">{section.title}</span>
      <textarea
        className="input--bare dna-field__body"
        rows={Math.max(3, Math.min(14, body.split("\n").length + 1))}
        placeholder={section.prompt}
        value={body}
        onChange={(e) => setBody(e.target.value)}
      />
      {saved && (
        <span className="dna-field__meta faint">
          Modifié {relativeTime(saved)}
        </span>
      )}
    </label>
  );
}
