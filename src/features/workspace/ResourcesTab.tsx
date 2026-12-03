import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { File, Folder, Globe, Link2, Plus, Trash2 } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk } from "@/lib/queries";
import { Button, IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import type { AppError } from "@/lib/types";
import { toast } from "@/app/store";

const ICON = { link: <Globe />, file: <File />, folder: <Folder /> };

export function ResourcesTab({ projectId }: { projectId: string }) {
  const qc = useQueryClient();
  const { data: list = [] } = useQuery({
    queryKey: qk.resources(projectId),
    queryFn: () => ipc.resourceList(projectId),
  });
  const [title, setTitle] = useState("");
  const [url, setUrl] = useState("");
  const refresh = () =>
    qc.invalidateQueries({ queryKey: qk.resources(projectId) });

  const add = async (t: string, u: string) => {
    try {
      await ipc.resourceAdd(projectId, t, u);
      setTitle("");
      setUrl("");
      refresh();
    } catch (e) {
      toast.error(e as AppError);
    }
  };
  const pick = async (directory: boolean) => {
    const p = await openDialog({
      directory,
      title: directory ? "Choisir un dossier" : "Choisir un fichier",
    });
    if (typeof p === "string") add("", p);
  };

  return (
    <div className="resources">
      <form
        className="resource-form glass glass--thin"
        onSubmit={(e) => {
          e.preventDefault();
          if (url.trim()) add(title.trim(), url.trim());
        }}
      >
        <input
          className="input"
          placeholder="https://… ou C:\chemin\vers\fichier"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          aria-label="Adresse"
        />
        <input
          className="input"
          placeholder="Titre (facultatif)"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          aria-label="Titre"
        />
        <Button
          type="submit"
          variant="primary"
          icon={<Plus />}
          disabled={!url.trim()}
        >
          Ajouter
        </Button>
        <Button variant="ghost" icon={<File />} onClick={() => pick(false)}>
          Fichier…
        </Button>
        <Button variant="ghost" icon={<Folder />} onClick={() => pick(true)}>
          Dossier…
        </Button>
      </form>
      {list.length === 0 ? (
        <EmptyState icon={<Link2 />} title="Aucune ressource">
          Documentation, maquettes, dossiers d'assets ailleurs sur le disque :
          gardez à portée ce qui sert au projet.
        </EmptyState>
      ) : (
        <div className="resource-list">
          {list.map((r) => (
            <div key={r.id} className="resource glass glass--thin">
              <button
                className="resource__open"
                onClick={() =>
                  ipc
                    .openResource(r.id)
                    .catch((e) => toast.error(e as AppError))
                }
              >
                {ICON[r.kind]}
                <span className="resource__title truncate">{r.title}</span>
                <span className="resource__url mono truncate">{r.url}</span>
              </button>
              <IconButton
                size="sm"
                label="Retirer"
                onClick={() => ipc.resourceRemove(r.id).then(refresh)}
              >
                <Trash2 />
              </IconButton>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
