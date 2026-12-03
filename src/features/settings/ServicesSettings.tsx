import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { KeyRound } from "lucide-react";
import { Button } from "@/components/Button";
import { ipc } from "@/lib/ipc";
import type { AppError, ServiceInfo, ServiceProvider } from "@/lib/types";
import { confirm, toast } from "@/app/store";

const HELP: Record<ServiceProvider, { hint: string; url: string }> = {
  vercel: {
    hint: "Jeton créé dans Vercel › Account Settings › Tokens.",
    url: "https://vercel.com/account/tokens",
  },
  netlify: {
    hint: "Jeton d'accès personnel Netlify (User settings › Applications).",
    url: "https://app.netlify.com/user/applications#personal-access-tokens",
  },
  github: {
    hint: "Jeton GitHub avec accès en lecture aux dépôts et à Actions.",
    url: "https://github.com/settings/personal-access-tokens",
  },
};

/** Hosting and CI accounts. Tokens are checked, then kept in the Windows credential vault. */
export function ServicesSettings() {
  const { data: services = [] } = useQuery({
    queryKey: ["services"],
    queryFn: ipc.serviceList,
  });
  return (
    <div>
      <p className="faint services-intro">
        Worket lit l'état de vos déploiements et de vos workflows avec ces
        comptes, en lecture seule. Chaque jeton est vérifié auprès du service
        puis rangé dans le Gestionnaire d'identification Windows : il n'est
        jamais affiché, écrit dans les sauvegardes, ni envoyé à l'assistant.
      </p>
      {services.map((s) => (
        <ServiceRow key={s.provider} service={s} />
      ))}
    </div>
  );
}

function ServiceRow({ service: s }: { service: ServiceInfo }) {
  const qc = useQueryClient();
  const [token, setToken] = useState("");
  const [replacing, setReplacing] = useState(false);
  const [busy, setBusy] = useState(false);
  const help = HELP[s.provider];
  const refresh = () => qc.invalidateQueries({ queryKey: ["services"] });

  const connect = async () => {
    setBusy(true);
    try {
      const info = await ipc.serviceConnect(s.provider, token);
      setToken("");
      setReplacing(false);
      toast.success(`${s.label} connecté : ${info.account}`);
      refresh();
    } catch (e) {
      toast.error(e as AppError);
    } finally {
      setBusy(false);
    }
  };
  const disconnect = async () => {
    const ok = await confirm({
      title: `Déconnecter ${s.label} ?`,
      message:
        "Le jeton est retiré du coffre de Windows. Les liaisons des projets sont gardées ; elles redeviendront lisibles si vous reconnectez le compte.",
      confirmLabel: "Déconnecter",
      danger: true,
    });
    if (!ok) return;
    ipc
      .serviceDisconnect(s.provider)
      .then(refresh)
      .catch((e) => toast.error(e as AppError));
  };

  return (
    <div className="setting-row">
      <span>
        {s.label}
        <small className="faint">
          {s.connected
            ? `Connecté${s.account ? ` en tant que ${s.account}` : ""}`
            : help.hint}{" "}
          {!s.connected && (
            <button
              className="link-btn"
              onClick={() => openUrl(help.url).catch(() => {})}
            >
              Créer un jeton
            </button>
          )}
        </small>
      </span>
      {s.connected && !replacing ? (
        <div className="ai-key">
          <span className="ai-key__ok">
            <KeyRound /> Jeton enregistré
          </span>
          <Button size="sm" variant="ghost" onClick={() => setReplacing(true)}>
            Remplacer
          </Button>
          <Button size="sm" variant="ghost" onClick={disconnect}>
            Déconnecter
          </Button>
        </div>
      ) : (
        <form
          className="ai-key"
          onSubmit={(e) => {
            e.preventDefault();
            connect();
          }}
        >
          <input
            className="input input--sm mono"
            type="password"
            autoComplete="off"
            spellCheck={false}
            placeholder="Collez le jeton ici"
            value={token}
            onChange={(e) => setToken(e.target.value)}
            aria-label={`Jeton ${s.label}`}
          />
          <Button
            size="sm"
            variant="primary"
            type="submit"
            disabled={!token.trim() || busy}
          >
            {busy ? "Vérification…" : "Vérifier et enregistrer"}
          </Button>
        </form>
      )}
    </div>
  );
}
