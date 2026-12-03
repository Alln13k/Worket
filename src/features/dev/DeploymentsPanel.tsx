import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Bot,
  ExternalLink,
  Link2,
  Plus,
  RefreshCw,
  Unlink,
} from "lucide-react";
import { Button, IconButton } from "@/components/Button";
import { Dialog } from "@/components/Dialog";
import { EmptyState } from "@/components/EmptyState";
import { ipc } from "@/lib/ipc";
import {
  DEPLOY_PROVIDER_LABELS,
  deployFailurePrompt,
  deployStateLabel,
} from "@/lib/devenv";
import { relativeTime } from "@/lib/format";
import type {
  AppError,
  Deployment,
  ServiceProvider,
  ServiceTarget,
} from "@/lib/types";
import { confirm, toast, useUi } from "@/app/store";

/** Live state of the project's deployments and CI runs, read from the providers. */
export function DeploymentsPanel({ projectId }: { projectId: string }) {
  const qc = useQueryClient();
  const navigate = useNavigate();
  const [linking, setLinking] = useState(false);
  const { data: services = [] } = useQuery({
    queryKey: ["services"],
    queryFn: ipc.serviceList,
  });
  const { data, isFetching, refetch } = useQuery({
    queryKey: ["deployments", projectId],
    queryFn: () => ipc.serviceDeployments(projectId),
    refetchInterval: (q) =>
      q.state.data?.some((l) =>
        l.deployments.some(
          (d) => d.state === "building" || d.state === "queued",
        ),
      )
        ? 15_000
        : false,
  });
  const connected = services.filter((s) => s.connected);

  const unlink = async (id: string, name: string) => {
    const ok = await confirm({
      title: `Délier ${name} ?`,
      message:
        "Worket n'affichera plus ses déploiements ici. Rien n'est modifié chez le fournisseur.",
      confirmLabel: "Délier",
    });
    if (!ok) return;
    await ipc.serviceUnlink(id).catch((e) => toast.error(e as AppError));
    qc.invalidateQueries({ queryKey: ["deployments", projectId] });
  };

  if (!data) return <div className="spinner" />;

  return (
    <div className="deploys">
      <div className="git-head">
        <span className="faint">
          Lecture seule, depuis les API des services.
        </span>
        <div className="deploys__tools">
          {data.length > 0 && (
            <IconButton label="Actualiser" onClick={() => refetch()}>
              <RefreshCw className={isFetching ? "spin" : ""} />
            </IconButton>
          )}
          <Button
            size="sm"
            icon={<Plus />}
            onClick={() =>
              connected.length
                ? setLinking(true)
                : navigate("/settings#services")
            }
          >
            {connected.length ? "Relier" : "Connecter un service"}
          </Button>
        </div>
      </div>

      {data.length === 0 ? (
        <EmptyState icon={<Link2 />} title="Aucun service relié">
          {connected.length
            ? "Reliez ce projet à son site Vercel ou Netlify, ou à son dépôt GitHub, pour suivre ses déploiements."
            : "Connectez Vercel, Netlify ou GitHub dans Réglages › Services, puis reliez ce projet."}
        </EmptyState>
      ) : (
        data.map(({ link, deployments, error }) => (
          <section key={link.id} className="deploys__link">
            <header>
              <strong>{link.targetName}</strong>
              <span className="faint">
                {DEPLOY_PROVIDER_LABELS[link.provider]}
              </span>
              <IconButton
                label="Délier"
                onClick={() => unlink(link.id, link.targetName)}
              >
                <Unlink />
              </IconButton>
            </header>
            {error ? (
              <p className="danger-text deploys__error">{error}</p>
            ) : deployments.length === 0 ? (
              <p className="faint">Aucun déploiement renvoyé par le service.</p>
            ) : (
              <ul className="deploys__list">
                {deployments.map((d) => (
                  <DeployRow key={d.id} d={d} />
                ))}
              </ul>
            )}
          </section>
        ))
      )}

      {linking && (
        <LinkDialog
          projectId={projectId}
          providers={connected.map((s) => s.provider)}
          onClose={() => setLinking(false)}
          onLinked={() => {
            setLinking(false);
            qc.invalidateQueries({ queryKey: ["deployments", projectId] });
          }}
        />
      )}
    </div>
  );
}

function DeployRow({ d }: { d: Deployment }) {
  return (
    <li className={`deploy deploy--${d.state}`}>
      <span className="deploy__dot" />
      <div className="deploy__text">
        <span className="deploy__state">
          {deployStateLabel(d.state, d.provider, d.rawState)}
          {d.environment && <span className="tag">{d.environment}</span>}
        </span>
        <span className="faint truncate">
          {[d.message, d.branch, d.createdAt && relativeTime(d.createdAt)]
            .filter(Boolean)
            .join(" · ")}
        </span>
        {d.error && <span className="danger-text deploy__err">{d.error}</span>}
      </div>
      {d.state === "error" && (
        <IconButton
          label="Analyser avec l'assistant"
          onClick={() => useUi.getState().askAssistant(deployFailurePrompt(d))}
        >
          <Bot />
        </IconButton>
      )}
      {d.url && d.state === "ready" && (
        <IconButton
          label="Ouvrir le site"
          onClick={() => openUrl(d.url!).catch(() => {})}
        >
          <ExternalLink />
        </IconButton>
      )}
      {d.dashboardUrl && (
        <Button
          size="sm"
          variant="ghost"
          onClick={() => openUrl(d.dashboardUrl!).catch(() => {})}
        >
          Détails
        </Button>
      )}
    </li>
  );
}

function LinkDialog({
  projectId,
  providers,
  onClose,
  onLinked,
}: {
  projectId: string;
  providers: ServiceProvider[];
  onClose: () => void;
  onLinked: () => void;
}) {
  const [provider, setProvider] = useState<ServiceProvider>(providers[0]);
  const [filter, setFilter] = useState("");
  const {
    data: targets,
    error,
    isFetching,
  } = useQuery({
    queryKey: ["service-targets", provider],
    queryFn: () => ipc.serviceTargets(provider),
  });
  const pick = async (t: ServiceTarget) => {
    try {
      await ipc.serviceLink(projectId, provider, t);
      toast.success(`${t.name} relié`);
      onLinked();
    } catch (e) {
      toast.error(e as AppError);
    }
  };
  const shown = (targets ?? []).filter((t) =>
    t.name.toLowerCase().includes(filter.toLowerCase()),
  );
  return (
    <Dialog
      open
      onClose={onClose}
      title="Relier un service"
      description="Choisissez le site ou le dépôt qui correspond à ce projet."
    >
      <div className="link-dialog">
        <div className="segmented">
          {providers.map((p) => (
            <button
              key={p}
              className={p === provider ? "on" : ""}
              onClick={() => setProvider(p)}
            >
              {DEPLOY_PROVIDER_LABELS[p]}
            </button>
          ))}
        </div>
        <input
          className="input"
          placeholder="Filtrer"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        />
        {error ? (
          <p className="danger-text">
            {(error as unknown as AppError).message}
          </p>
        ) : isFetching && !targets ? (
          <div className="spinner" />
        ) : (
          <ul className="link-dialog__list">
            {shown.slice(0, 100).map((t) => (
              <li key={t.id}>
                <button onClick={() => pick(t)}>
                  <strong>{t.name}</strong>
                  {t.url && <span className="faint truncate">{t.url}</span>}
                </button>
              </li>
            ))}
            {shown.length === 0 && <p className="faint">Rien à afficher.</p>}
          </ul>
        )}
      </div>
    </Dialog>
  );
}
