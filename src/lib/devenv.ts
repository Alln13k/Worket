// Pure helpers for the developer workspace (no React, no IPC).
import type {
  DevScript,
  EnvComponent,
  EnvKind,
  Environment,
  ProcessRun,
  ProfileInput,
  ProfileStep,
  RunLine,
  RunStatus,
} from "./types";

export const KIND_LABELS: Record<EnvKind, string> = {
  desktop: "Application de bureau",
  web: "Application web",
  mobile: "Application mobile",
  backend: "Service backend",
  library: "Bibliothèque",
  cli: "Outil en ligne de commande",
  game: "Jeu",
  static: "Site statique",
  container: "Conteneurs Docker",
  unknown: "Projet non reconnu",
};

export const CONFIDENCE_LABELS: Record<Environment["confidence"], string> = {
  high: "Détection sûre",
  medium: "Détection partielle",
  low: "Rien de reconnu",
};

export const RUN_STATUS_LABELS: Record<RunStatus, string> = {
  running: "En cours",
  exited: "Terminé",
  failed: "Échec",
  stopped: "Arrêté",
};

export const SCRIPT_KIND_LABELS: Record<string, string> = {
  dev: "Lancer",
  build: "Construire",
  test: "Tester",
  lint: "Vérifier",
  preview: "Prévisualiser",
  install: "Installer",
  other: "Autres",
};

export const COMPONENT_LABELS: Record<string, string> = {
  node: "Node.js",
  rust: "Rust",
  python: "Python",
  go: "Go",
  php: "PHP",
  java: "Java / JVM",
  dotnet: ".NET",
  dart: "Dart / Flutter",
  godot: "Godot",
  unity: "Unity",
  docker: "Docker",
  static: "Site statique",
};

/** Registry used to look up latest versions, by component ecosystem. */
export function ecosystemOf(componentId: string): string | null {
  return ["node", "rust", "python", "go"].includes(componentId)
    ? componentId
    : null;
}

function parts(v: string): number[] | null {
  const m = /(\d+)(?:\.(\d+))?(?:\.(\d+))?/.exec(v);
  if (!m) return null;
  return [m[1], m[2], m[3]].filter((x) => x !== undefined).map(Number);
}

/** How far a declared version (or range) is behind the latest release. */
export function compareVersion(
  declared: string,
  latest: string,
): "major" | "minor" | "patch" | "current" | null {
  const d = parts(declared);
  const l = parts(latest);
  if (!d || !l || l.length < 1) return null;
  const [dMaj, dMin, dPat] = d;
  const [lMaj, lMin = 0, lPat = 0] = l;
  if (lMaj > dMaj) return "major";
  if (lMaj < dMaj) return "current";
  if (dMin === undefined) return "current";
  if (lMin > dMin) return "minor";
  if (lMin < dMin || dPat === undefined) return "current";
  return lPat > dPat ? "patch" : "current";
}

export function runDuration(run: ProcessRun, now = Date.now()): number {
  const end = run.endedAt ? new Date(run.endedAt).getTime() : now;
  return Math.max(
    0,
    Math.round((end - new Date(run.startedAt).getTime()) / 1000),
  );
}

/** The command that starts the app in development, best first. */
export function devScript(
  c: EnvComponent,
  desktop: boolean,
): DevScript | undefined {
  const order = desktop
    ? [
        "tauri dev",
        "dev",
        "start",
        "serve",
        "runserver",
        "uvicorn",
        "flask run",
        "go run",
        "cargo run",
      ]
    : [
        "dev",
        "start",
        "serve",
        "runserver",
        "uvicorn",
        "flask run",
        "artisan serve",
        "go run",
        "cargo run",
      ];
  for (const name of order) {
    const s = c.scripts.find((x) => x.name === name && x.kind === "dev");
    if (s) return s;
  }
  return c.scripts.find((s) => s.kind === "dev");
}

function newStep(id: number, p: Partial<ProfileStep>): ProfileStep {
  return {
    id: `s${id}`,
    name: "",
    kind: "process",
    command: "",
    cwd: "",
    url: "",
    dependsOn: [],
    ready: null,
    restartOnFailure: false,
    enabled: true,
    ...p,
  };
}

export function emptyStep(existing: ProfileStep[]): ProfileStep {
  let n = existing.length + 1;
  while (existing.some((s) => s.id === `s${n}`)) n++;
  return newStep(n, { name: `Étape ${existing.length + 1}` });
}

/** Launch profiles suggested from what was detected. Never invents a command. */
export function profileTemplates(env: Environment): ProfileInput[] {
  const out: ProfileInput[] = [];
  const desktop = env.kind === "desktop";
  let n = 1;

  // Development: compose services first, then each app component.
  const steps: ProfileStep[] = [];
  const services = env.components
    .filter((c) => c.id === "docker")
    .map((c) => c.scripts.find((s) => s.name === "compose up"))
    .filter((s): s is DevScript => !!s);
  const dockerComp = env.components.find((c) => c.id === "docker");
  const serviceIds: string[] = [];
  for (const s of services.slice(0, 1)) {
    const step = newStep(n++, {
      name: "Services Docker",
      command: s.command,
      cwd: dockerComp?.path ?? "",
    });
    serviceIds.push(step.id);
    steps.push(step);
  }
  const apps = env.components.filter((c) => c.id !== "docker");
  // In a Tauri app the desktop dev command already runs the web server.
  const withTauri = apps.some((c) =>
    c.scripts.some((s) => s.name === "tauri dev"),
  );
  for (const c of apps) {
    if (withTauri && c.id === "rust") continue;
    const s = devScript(c, desktop);
    if (!s) continue;
    const port = s.name === "tauri dev" ? null : c.defaultPort;
    const step = newStep(n++, {
      name: c.path
        ? `${c.name} (${c.path})`
        : s.name === "tauri dev"
          ? "Application"
          : "Serveur de développement",
      command: s.command,
      cwd: c.path,
      dependsOn: [...serviceIds],
      ready: port ? { kind: "port", value: String(port) } : null,
    });
    steps.push(step);
    if (port && !desktop && env.kind !== "backend") {
      steps.push(
        newStep(n++, {
          name: "Ouvrir dans le navigateur",
          kind: "url",
          url: `http://localhost:${port}`,
          dependsOn: [step.id],
        }),
      );
    }
  }
  if (steps.some((s) => s.kind === "process" && !serviceIds.includes(s.id))) {
    out.push({ name: "Développement", steps, isDefault: true });
  }

  // Check: lint then tests, one after the other.
  const checks: ProfileStep[] = [];
  for (const kind of ["lint", "test"] as const) {
    for (const c of env.components) {
      const s = c.scripts.find((x) => x.kind === kind);
      if (!s) continue;
      const prev = checks[checks.length - 1];
      checks.push(
        newStep(checks.length + 1, {
          name: `${kind === "lint" ? "Vérifier" : "Tester"}${c.path ? ` (${c.path})` : ""}`,
          kind: "task",
          command: s.command,
          cwd: c.path,
          dependsOn: prev ? [prev.id] : [],
        }),
      );
    }
  }
  if (checks.length > 0)
    out.push({ name: "Vérifier", steps: checks, isDefault: false });
  return out;
}

/** What to ask the assistant when a run fails. */
export function failurePrompt(run: ProcessRun, lines: RunLine[]): string {
  const tail = lines
    .slice(-80)
    .map((l) => (l.err ? `! ${l.text}` : `  ${l.text}`))
    .join("\n");
  return [
    `La commande \`${run.command}\` (dossier : ${run.cwd || "racine du projet"}) s'est terminée ` +
      (run.exitCode !== null
        ? `avec le code ${run.exitCode}.`
        : "sans code de sortie."),
    "Voici la fin de sa sortie (les lignes « ! » viennent de stderr) :",
    "```",
    tail || "(aucune sortie)",
    "```",
    "Explique la cause. Sépare clairement ce que la sortie prouve (erreurs confirmées) de tes hypothèses, " +
      "et propose des étapes de correction. Ne suppose pas un succès que la sortie ne montre pas. " +
      "Si tu proposes une commande, montre-la telle quelle sans l'exécuter.",
  ].join("\n");
}

export const DEPLOY_PROVIDER_LABELS: Record<string, string> = {
  vercel: "Vercel",
  netlify: "Netlify",
  github: "GitHub Actions",
};

/** What a deployment state means, worded so success is only claimed when the provider confirmed it. */
export function deployStateLabel(
  state: string,
  provider: string,
  raw: string,
): string {
  const who = DEPLOY_PROVIDER_LABELS[provider] ?? provider;
  switch (state) {
    case "ready":
      return provider === "github"
        ? `Réussi (confirmé par ${who})`
        : `En ligne (confirmé par ${who})`;
    case "error":
      return `Échec signalé par ${who}`;
    case "building":
      return "En cours";
    case "queued":
      return "En attente";
    case "canceled":
      return "Annulé";
    default:
      return `État « ${raw || "inconnu"} » non reconnu`;
  }
}

/** What to ask the assistant about a failed deployment. Only what the provider reported is given. */
export function deployFailurePrompt(d: {
  provider: string;
  rawState: string;
  error: string | null;
  message: string | null;
  branch: string | null;
  environment: string | null;
  dashboardUrl: string | null;
}): string {
  const who = DEPLOY_PROVIDER_LABELS[d.provider] ?? d.provider;
  return [
    `${who} signale l'état « ${d.rawState} » pour un déploiement` +
      (d.branch ? ` de la branche ${d.branch}` : "") +
      (d.environment ? ` (${d.environment})` : "") +
      ".",
    d.message ? `Commit : ${d.message}` : "",
    d.error
      ? `Message d'erreur fourni par ${who} : ${d.error}`
      : `${who} ne fournit pas de message d'erreur ici ; le journal complet est sur son tableau de bord.`,
    "Aide-moi à comprendre l'échec. Sépare ce que ces informations prouvent de tes hypothèses, " +
      "dis ce qu'il faudrait vérifier dans le journal de build, et ne présente rien comme corrigé ou déployé.",
  ]
    .filter(Boolean)
    .join("\n");
}
