import { useEffect, useState } from "react";
import { useLocation } from "react-router-dom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Check,
  Code2,
  DatabaseBackup,
  Plus,
  RefreshCw,
  Search,
  Star,
  Trash2,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useApps, useSettings } from "@/lib/queries";
import { formatBytes, relativeTime } from "@/lib/format";
import { Button, IconButton } from "@/components/Button";
import type { AppError, Settings } from "@/lib/types";
import { confirm, toast } from "@/app/store";
import { useUpdater } from "@/features/updater/useUpdater";
import {
  CustomThemeEditor,
  ThemeGallery,
  WindowControlsSetting,
} from "./ThemeSettings";
import { AssistantSettings } from "./AssistantSettings";
import { ServicesSettings } from "./ServicesSettings";

export function SettingsPage() {
  const { hash } = useLocation();
  useEffect(() => {
    if (hash)
      document
        .getElementById(hash.slice(1))
        ?.scrollIntoView({ behavior: "smooth", block: "start" });
  }, [hash]);
  return (
    <div className="page settings">
      <header className="page-head">
        <h1>Réglages</h1>
      </header>
      <Appearance />
      <Section
        id="assistant"
        title="Assistant IA"
        lede="Une IA qui lit vos projets et propose des actions, avec le fournisseur de votre choix."
      >
        <AssistantSettings />
      </Section>
      <Section
        id="services"
        title="Services"
        lede="Vercel, Netlify et GitHub, pour suivre vos déploiements depuis chaque projet."
      >
        <ServicesSettings />
      </Section>
      <Apps />
      <Ignore />
      <Backups />
      <Updates />
    </div>
  );
}

function useSet() {
  const qc = useQueryClient();
  return async (key: string, value: string) => {
    try {
      const s = await ipc.settingsSet(key, value);
      qc.setQueryData<Settings>(qk.settings, s);
    } catch (e) {
      toast.error(e as AppError);
    }
  };
}

function Section({
  id,
  title,
  lede,
  children,
}: {
  id?: string;
  title: string;
  lede?: string;
  children: React.ReactNode;
}) {
  return (
    <section id={id} className="settings-section panel glass">
      <div className="settings-section__head">
        <h2>{title}</h2>
        {lede && <p className="muted">{lede}</p>}
      </div>
      {children}
    </section>
  );
}

function Appearance() {
  const { data: s } = useSettings();
  const set = useSet();
  if (!s) return null;
  return (
    <Section
      title="Apparence"
      lede="Chaque thème existe en clair et en sombre."
    >
      <ThemeGallery />
      {s.appTheme === "custom" && <CustomThemeEditor />}
      <div className="setting-row">
        <span>Mode</span>
        <div
          className="segmented"
          role="radiogroup"
          aria-label="Mode clair ou sombre"
        >
          {(
            [
              ["system", "Système"],
              ["light", "Clair"],
              ["dark", "Sombre"],
            ] as const
          ).map(([v, l]) => (
            <button
              key={v}
              role="radio"
              aria-checked={s.theme === v}
              className={s.theme === v ? "on" : ""}
              onClick={() => set("theme", v)}
            >
              {l}
            </button>
          ))}
        </div>
      </div>
      <label className="setting-row">
        <span>
          Réduire la transparence
          <small className="faint">
            Surfaces opaques, utile sur les machines modestes ou pour plus de
            contraste.
          </small>
        </span>
        <input
          type="checkbox"
          className="switch"
          checked={s.reduceTransparency}
          onChange={(e) => set("reduceTransparency", String(e.target.checked))}
        />
      </label>
      <WindowControlsSetting />
    </Section>
  );
}

function Apps() {
  const qc = useQueryClient();
  const { data: apps = [] } = useApps();
  const { data: s } = useSettings();
  const set = useSet();
  const [busy, setBusy] = useState(false);
  const refresh = () => qc.invalidateQueries({ queryKey: qk.apps });

  const detect = async () => {
    setBusy(true);
    try {
      const found = await ipc.appsDetect();
      qc.setQueryData(qk.apps, found);
      toast.success(
        `${found.filter((a) => a.detected).length} éditeur(s) détecté(s)`,
      );
    } catch (e) {
      toast.error(e as AppError);
    } finally {
      setBusy(false);
    }
  };
  const add = async () => {
    const exe = await openDialog({
      title: "Choisir l'exécutable de l'application",
      filters: [{ name: "Applications", extensions: ["exe", "cmd", "bat"] }],
    });
    if (typeof exe !== "string") return;
    const name = exe
      .split(/[\\/]/)
      .pop()!
      .replace(/\.(exe|cmd|bat)$/i, "");
    try {
      await ipc.appsSave({ name, exePath: exe, args: ["{path}"] });
      refresh();
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return (
    <Section
      id="apps"
      title="Applications"
      lede="Les éditeurs proposés pour ouvrir un projet. {path} est remplacé par le dossier ou le fichier."
    >
      <div className="app-list">
        {apps.length === 0 && (
          <p className="faint">
            Aucune application. Lancez une détection ou ajoutez un exécutable.
          </p>
        )}
        {apps.map((a) => (
          <div
            key={a.id}
            className={`app-row ${a.enabled ? "" : "app-row--off"}`}
          >
            <Code2 />
            <div className="app-row__info">
              <span className="app-row__name">
                {a.name}
                {a.detected && <span className="tag">détecté</span>}
                {s?.defaultAppId === a.id && (
                  <span className="tag tag--cat">par défaut</span>
                )}
              </span>
              <span
                className={`mono truncate ${a.available ? "faint" : "warn"}`}
                title={a.exePath}
              >
                {!a.available && <AlertTriangle className="inline-icon" />}{" "}
                {a.available ? a.exePath : `Introuvable : ${a.exePath}`}
              </span>
              <AppArgs
                id={a.id}
                name={a.name}
                exePath={a.exePath}
                args={a.args}
                onSaved={refresh}
              />
            </div>
            <IconButton
              size="sm"
              label="Utiliser par défaut"
              disabled={!a.enabled}
              onClick={() =>
                set("defaultAppId", s?.defaultAppId === a.id ? "" : a.id)
              }
            >
              <Star className={s?.defaultAppId === a.id ? "filled" : ""} />
            </IconButton>
            <input
              type="checkbox"
              className="switch"
              aria-label={`Activer ${a.name}`}
              checked={a.enabled}
              onChange={(e) =>
                ipc.appsSetEnabled(a.id, e.target.checked).then(refresh)
              }
            />
            <IconButton
              size="sm"
              label="Retirer"
              onClick={async () => {
                if (
                  await confirm({
                    title: `Retirer ${a.name} ?`,
                    message:
                      "L'application reste installée sur votre ordinateur.",
                    confirmLabel: "Retirer",
                  })
                )
                  ipc.appsRemove(a.id).then(refresh);
              }}
            >
              <Trash2 />
            </IconButton>
          </div>
        ))}
      </div>
      <div className="row-actions">
        <Button icon={<Search />} onClick={detect} disabled={busy}>
          Détecter les éditeurs
        </Button>
        <Button icon={<Plus />} onClick={add}>
          Ajouter un exécutable…
        </Button>
      </div>
    </Section>
  );
}

function AppArgs({
  id,
  name,
  exePath,
  args,
  onSaved,
}: {
  id: string;
  name: string;
  exePath: string;
  args: string[];
  onSaved: () => void;
}) {
  const initial = args.join(" ");
  const [value, setValue] = useState(initial);
  const save = () => {
    if (value === initial) return;
    const next = value.trim() ? value.trim().split(/\s+/) : [];
    ipc
      .appsSave({ id, name, exePath, args: next })
      .then(onSaved)
      .catch((e) => toast.error(e as AppError));
  };
  return (
    <label className="app-row__args">
      <span className="faint">Arguments</span>
      <input
        className="input input--sm mono"
        value={value}
        onChange={(e) => setValue(e.target.value)}
        onBlur={save}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      />
    </label>
  );
}

function Ignore() {
  const { data: s } = useSettings();
  const set = useSet();
  const [value, setValue] = useState("");
  useEffect(() => {
    if (s) setValue(s.ignore.join("\n"));
  }, [s]);
  if (!s) return null;
  const save = () => {
    const list = value
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean);
    if (list.join("\n") !== s.ignore.join("\n"))
      set("ignore", list.join(",")).then(() =>
        toast.success("Exclusions enregistrées"),
      );
  };
  return (
    <Section
      title="Dossiers ignorés"
      lede="Cachés de l'explorateur, de la recherche et de l'historique. Un nom par ligne."
    >
      <textarea
        className="textarea mono"
        rows={6}
        value={value}
        onChange={(e) => setValue(e.target.value)}
        onBlur={save}
      />
    </Section>
  );
}

function Backups() {
  const qc = useQueryClient();
  const { data: s } = useSettings();
  const set = useSet();
  const { data: list = [] } = useQuery({
    queryKey: qk.backups,
    queryFn: ipc.backupList,
  });
  const { data: dir } = useQuery({
    queryKey: ["data-dir"],
    queryFn: ipc.dataDirPath,
    staleTime: Infinity,
  });
  const refresh = () => qc.invalidateQueries({ queryKey: qk.backups });

  const restore = async (fileName: string) => {
    const ok = await confirm({
      title: "Restaurer cette sauvegarde ?",
      message:
        "Les données de Worket (projets, notes, sessions…) reviennent à l'état de cette sauvegarde. L'état actuel est d'abord sauvegardé, vous pourrez y revenir. Vos fichiers de projet ne sont pas concernés.",
      confirmLabel: "Restaurer",
      danger: true,
    });
    if (!ok) return;
    try {
      await ipc.backupRestore(fileName);
      qc.invalidateQueries();
      toast.success("Sauvegarde restaurée");
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return (
    <Section
      title="Sauvegardes"
      lede="Une sauvegarde automatique par jour de la base Worket. Vos fichiers de projet ne sont jamais copiés."
    >
      {s && (
        <label className="setting-row">
          <span>Nombre de sauvegardes conservées</span>
          <input
            type="number"
            className="input input--sm input--num"
            min={1}
            max={90}
            defaultValue={s.backupKeep}
            onBlur={(e) =>
              e.target.value !== String(s.backupKeep) &&
              set("backupKeep", e.target.value)
            }
          />
        </label>
      )}
      <div className="backup-list">
        {list.length === 0 && (
          <p className="faint">Aucune sauvegarde pour l'instant.</p>
        )}
        {list.slice(0, 12).map((b) => (
          <div key={b.fileName} className="backup-row">
            <DatabaseBackup />
            <span className="truncate">
              {b.createdAt ? relativeTime(b.createdAt) : b.fileName}
            </span>
            <span className="faint mono truncate">{b.fileName}</span>
            <span className="faint">{formatBytes(b.size)}</span>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => restore(b.fileName)}
            >
              Restaurer
            </Button>
          </div>
        ))}
      </div>
      <div className="row-actions">
        <Button
          icon={<DatabaseBackup />}
          onClick={() =>
            ipc
              .backupCreate()
              .then(() => {
                refresh();
                toast.success("Sauvegarde créée");
              })
              .catch((e) => toast.error(e as AppError))
          }
        >
          Sauvegarder maintenant
        </Button>
        {dir && (
          <span className="faint mono truncate" title={dir}>
            {dir}
          </span>
        )}
      </div>
    </Section>
  );
}

function Updates() {
  const { data: s } = useSettings();
  const set = useSet();
  const u = useUpdater();
  const { data: version } = useQuery({
    queryKey: ["version"],
    queryFn: getVersion,
    staleTime: Infinity,
  });
  return (
    <Section
      title="Mises à jour"
      lede="Worket vérifie les nouvelles versions publiées sur GitHub, les installe et redémarre."
    >
      <div className="setting-row">
        <span>
          Version installée <strong>{version ?? "…"}</strong>
          <small className="faint">
            {u.phase === "upToDate" && "Vous avez la dernière version."}
            {u.phase === "checking" && "Recherche en cours…"}
            {u.phase === "available" &&
              `La version ${u.version} est disponible.`}
            {u.phase === "downloading" &&
              `Téléchargement… ${Math.round(u.progress * 100)} %`}
            {u.phase === "ready" && "Installation terminée, redémarrage…"}
            {u.phase === "error" && `Vérification impossible : ${u.error}`}
          </small>
        </span>
        {u.phase === "available" ? (
          <Button variant="primary" onClick={u.install}>
            Installer et redémarrer
          </Button>
        ) : (
          <Button
            icon={u.phase === "upToDate" ? <Check /> : <RefreshCw />}
            onClick={() => u.checkNow()}
            disabled={u.phase === "checking" || u.phase === "downloading"}
          >
            Rechercher une mise à jour
          </Button>
        )}
      </div>
      {s && (
        <label className="setting-row">
          <span>Vérifier automatiquement au démarrage</span>
          <input
            type="checkbox"
            className="switch"
            checked={s.checkUpdates}
            onChange={(e) => set("checkUpdates", String(e.target.checked))}
          />
        </label>
      )}
    </Section>
  );
}
