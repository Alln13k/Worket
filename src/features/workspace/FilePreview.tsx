import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { ExternalLink, FileQuestion, FolderSearch } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { fileName, formatBytes, dirName } from "@/lib/format";
import { Button } from "@/components/Button";
import { useUi } from "@/app/store";
import { useOpenIn } from "./useOpenIn";

export function FilePreview({
  projectId,
  relPath,
}: {
  projectId: string;
  relPath: string;
}) {
  const { data, error, isLoading } = useQuery({
    queryKey: ["preview", projectId, relPath],
    queryFn: () => ipc.fsPreview(projectId, relPath),
  });
  const { preferred, openIn, openDefault } = useOpenIn(projectId);

  // Viewing a file in Worket counts as opening it (session memory + recent files).
  useEffect(() => {
    const t = setTimeout(() => {
      const s = useUi.getState().sessions[projectId];
      ipc.fsMarkOpened(projectId, relPath, s?.id ?? null).catch(() => {});
    }, 800);
    return () => clearTimeout(t);
  }, [projectId, relPath]);

  return (
    <div className="preview">
      <header className="preview__head">
        <div className="preview__title">
          <h3 className="truncate">{fileName(relPath)}</h3>
          {dirName(relPath) && (
            <span className="mono faint truncate">{dirName(relPath)}</span>
          )}
        </div>
        <div className="preview__actions">
          {preferred && (
            <Button size="sm" onClick={() => openIn(preferred, relPath)}>
              Ouvrir dans {preferred.name}
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            icon={<ExternalLink />}
            onClick={() => openDefault(relPath)}
          >
            Application par défaut
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<FolderSearch />}
            onClick={() => ipc.revealInExplorer(projectId, relPath)}
          >
            Explorateur
          </Button>
        </div>
      </header>
      <div className="preview__body">
        {isLoading && <div className="spinner" />}
        {error && (
          <p className="faint">
            Aperçu impossible : {(error as { message?: string }).message}
          </p>
        )}
        {data?.type === "text" && (
          <>
            <pre className={`code code--${data.language}`}>
              <code>
                {data.content.split("\n").map((line, i) => (
                  <span key={i} className="code__line">
                    <span className="code__num">{i + 1}</span>
                    {line || " "}
                  </span>
                ))}
              </code>
            </pre>
            {data.truncated && (
              <p className="faint preview__note">
                Aperçu limité aux 512 premiers Ko.
              </p>
            )}
          </>
        )}
        {data?.type === "image" && (
          <div className="preview__image">
            <img src={data.dataUrl} alt={fileName(relPath)} />
          </div>
        )}
        {data?.type === "binary" && (
          <div className="empty">
            <FileQuestion />
            <h3>Pas d'aperçu pour ce type de fichier</h3>
            <p>{formatBytes(data.size)}. Ouvrez-le avec son application.</p>
            <Button onClick={() => openDefault(relPath)}>Ouvrir</Button>
          </div>
        )}
      </div>
    </div>
  );
}
