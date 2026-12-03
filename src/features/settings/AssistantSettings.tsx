// Settings → Assistant IA: provider, key (stored by Windows), address, model, test.
import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { KeyRound, PlugZap, RefreshCw } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useSettings } from "@/lib/queries";
import { Button } from "@/components/Button";
import type { AppError, ProviderId, Settings } from "@/lib/types";
import { confirm, toast } from "@/app/store";
import {
  aiProvidersKey,
  useAiProviders,
} from "@/features/assistant/AssistantPanel";

export function AssistantSettings() {
  const { data: s } = useSettings();
  const { data: providers = [] } = useAiProviders();
  const qc = useQueryClient();
  const [key, setKey] = useState("");
  const [replacing, setReplacing] = useState(false);
  const [models, setModels] = useState<string[]>([]);
  const [loadingModels, setLoadingModels] = useState(false);
  const [testing, setTesting] = useState(false);
  const [model, setModel] = useState(s?.aiModel ?? "");
  const [baseUrl, setBaseUrl] = useState(s?.aiBaseUrl ?? "");

  const p = providers.find((x) => x.id === s?.aiProvider);
  useEffect(() => setModel(s?.aiModel ?? ""), [s?.aiModel]);
  useEffect(() => setBaseUrl(s?.aiBaseUrl ?? ""), [s?.aiBaseUrl]);
  useEffect(() => {
    setModels([]);
    setReplacing(false);
    setKey("");
  }, [p?.id]);

  if (!s) return null;

  const set = async (k: string, v: string) => {
    try {
      qc.setQueryData<Settings>(qk.settings, await ipc.settingsSet(k, v));
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  const chooseProvider = async (id: string) => {
    const next = providers.find((x) => x.id === id);
    await set("aiProvider", id);
    await set("aiBaseUrl", "");
    await set("aiModel", next?.defaultModel ?? "");
  };

  const saveKey = async () => {
    if (!p || !key.trim()) return;
    try {
      await ipc.aiKeySet(p.id, key);
      setKey("");
      setReplacing(false);
      await qc.invalidateQueries({ queryKey: aiProvidersKey });
      toast.success(`Clé ${p.label} enregistrée dans Windows`);
      loadModels(p.id);
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  const deleteKey = async () => {
    if (!p) return;
    if (
      !(await confirm({
        title: `Supprimer la clé ${p.label} ?`,
        message:
          "Elle sera retirée du Gestionnaire d'identification de Windows.",
        confirmLabel: "Supprimer",
        danger: true,
      }))
    )
      return;
    try {
      await ipc.aiKeyDelete(p.id);
      await qc.invalidateQueries({ queryKey: aiProvidersKey });
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  const loadModels = async (id: ProviderId) => {
    setLoadingModels(true);
    try {
      const list = await ipc.aiModels(id);
      setModels(list);
      if (!list.length) toast.info("Aucun modèle trouvé : saisissez son nom.");
    } catch (e) {
      toast.error(e as AppError);
    } finally {
      setLoadingModels(false);
    }
  };

  const test = async () => {
    if (!p) return;
    setTesting(true);
    try {
      const answer = await ipc.aiTest(p.id, model);
      toast.success(
        `Connexion réussie. Réponse : « ${answer.trim().slice(0, 40)} »`,
      );
    } catch (e) {
      toast.error(e as AppError);
    } finally {
      setTesting(false);
    }
  };

  const keyOk = !!p && (!p.needsKey || p.hasKey);

  return (
    <div className="ai-settings">
      <div className="setting-row">
        <span>
          Fournisseur
          <small className="faint">
            Vous utilisez votre propre compte. Worket ne revend rien.
          </small>
        </span>
        <select
          className="select input--sm"
          value={s.aiProvider ?? ""}
          onChange={(e) => chooseProvider(e.target.value)}
          aria-label="Fournisseur d'IA"
        >
          <option value="" disabled>
            Choisir…
          </option>
          {providers.map((x) => (
            <option key={x.id} value={x.id}>
              {x.label}
            </option>
          ))}
        </select>
      </div>

      {p && p.needsKey && (
        <div className="setting-row">
          <span>
            Clé API
            <small className="faint">{p.keyHint}</small>
          </span>
          {p.hasKey && !replacing ? (
            <div className="ai-key">
              <span className="ai-key__ok">
                <KeyRound /> Clé enregistrée
              </span>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => setReplacing(true)}
              >
                Remplacer
              </Button>
              <Button size="sm" variant="ghost" onClick={deleteKey}>
                Supprimer
              </Button>
            </div>
          ) : (
            <form
              className="ai-key"
              onSubmit={(e) => {
                e.preventDefault();
                saveKey();
              }}
            >
              <input
                className="input input--sm mono"
                type="password"
                autoComplete="off"
                spellCheck={false}
                placeholder="Collez la clé ici"
                value={key}
                onChange={(e) => setKey(e.target.value)}
                aria-label={`Clé ${p.label}`}
              />
              <Button
                size="sm"
                variant="primary"
                type="submit"
                disabled={!key.trim()}
              >
                Enregistrer
              </Button>
            </form>
          )}
        </div>
      )}

      {p?.editableUrl && (
        <div className="setting-row">
          <span>
            Adresse du service
            <small className="faint">
              {p.id === "ollama"
                ? "Laissez vide pour Ollama sur ce PC."
                : "Adresse compatible OpenAI, se terminant souvent par /v1."}
            </small>
          </span>
          <input
            className="input input--sm mono"
            placeholder={p.baseUrl || "https://…/v1"}
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            onBlur={() =>
              baseUrl !== (s.aiBaseUrl ?? "") &&
              set("aiBaseUrl", baseUrl.trim())
            }
            aria-label="Adresse du service"
          />
        </div>
      )}

      {p && (
        <div className="setting-row">
          <span>
            Modèle
            <small className="faint">
              Choisissez dans la liste du fournisseur ou saisissez un nom.
            </small>
          </span>
          <div className="ai-key">
            <input
              className="input input--sm mono"
              list="ai-models"
              placeholder="nom du modèle"
              value={model}
              onChange={(e) => setModel(e.target.value)}
              onBlur={() =>
                model !== (s.aiModel ?? "") && set("aiModel", model.trim())
              }
              aria-label="Modèle"
            />
            <datalist id="ai-models">
              {models.map((m) => (
                <option key={m} value={m} />
              ))}
            </datalist>
            <Button
              size="sm"
              variant="ghost"
              icon={<RefreshCw />}
              disabled={!keyOk || loadingModels}
              onClick={() => loadModels(p.id)}
            >
              {loadingModels ? "Chargement…" : "Liste"}
            </Button>
          </div>
        </div>
      )}

      {p && (
        <div className="setting-row">
          <span>
            Vérifier
            <small className="faint">Envoie un court message de test.</small>
          </span>
          <Button
            size="sm"
            icon={<PlugZap />}
            disabled={!keyOk || !model.trim() || testing}
            onClick={test}
          >
            {testing ? "Test en cours…" : "Tester la connexion"}
          </Button>
        </div>
      )}

      <p className="ai-settings__privacy faint">
        Ce qui est envoyé : vos messages et ce que l'assistant lit dans le
        projet ouvert (fichiers, notes, DNA). Les clés restent dans le
        Gestionnaire d'identification de Windows et ne sont jamais dans les
        sauvegardes. L'assistant ne modifie ni ne supprime rien sans que vous
        cliquiez sur « Appliquer ».
      </p>
    </div>
  );
}
