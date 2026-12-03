import { describe, expect, it } from "vitest";
import {
  compareVersion,
  failurePrompt,
  profileTemplates,
  runDuration,
} from "./devenv";
import type { EnvComponent, Environment, ProcessRun } from "./types";

function comp(p: Partial<EnvComponent>): EnvComponent {
  return {
    id: "node",
    path: "",
    name: "app",
    frameworks: [],
    languages: [],
    packageManager: "npm",
    install: null,
    scripts: [],
    runtimes: [],
    configFiles: [],
    buildTools: [],
    dependencies: [],
    defaultPort: null,
    services: [],
    outputDir: null,
    ...p,
  };
}
function env(
  components: EnvComponent[],
  kind: Environment["kind"] = "web",
): Environment {
  return {
    kind,
    summary: "",
    confidence: "high",
    languages: [],
    components,
    detectedAt: "",
    corrected: false,
  };
}

describe("compareVersion", () => {
  it("grades the gap between a declared range and the latest release", () => {
    expect(compareVersion("^18.2.0", "19.1.0")).toBe("major");
    expect(compareVersion("^19.0.0", "19.1.0")).toBe("minor");
    expect(compareVersion("~19.1.0", "19.1.4")).toBe("patch");
    expect(compareVersion("19.1.4", "19.1.4")).toBe("current");
    expect(compareVersion("2", "2.9.1")).toBe("current");
    expect(compareVersion(">=0.110", "0.115.2")).toBe("minor");
    expect(compareVersion("v1.23.0", "v1.24.1")).toBe("minor");
  });
  it("gives up on what it cannot read", () => {
    expect(compareVersion("workspace", "1.0.0")).toBeNull();
    expect(compareVersion("*", "1.0.0")).toBeNull();
    expect(compareVersion("^1.0.0", "")).toBeNull();
  });
});

describe("profileTemplates", () => {
  it("starts compose services before the dev server and opens the browser", () => {
    const e = env([
      comp({
        scripts: [
          {
            name: "dev",
            command: "pnpm run dev",
            kind: "dev",
            source: "package.json",
          },
        ],
        defaultPort: 5173,
      }),
      comp({
        id: "docker",
        packageManager: null,
        scripts: [
          {
            name: "compose up",
            command: "docker compose up",
            kind: "dev",
            source: "compose.yaml",
          },
        ],
      }),
    ]);
    const [dev] = profileTemplates(e);
    expect(dev.name).toBe("Développement");
    expect(dev.isDefault).toBe(true);
    const services = dev.steps.find((s) => s.command === "docker compose up")!;
    const server = dev.steps.find((s) => s.command === "pnpm run dev")!;
    const browser = dev.steps.find((s) => s.kind === "url")!;
    expect(server.dependsOn).toEqual([services.id]);
    expect(server.ready).toEqual({ kind: "port", value: "5173" });
    expect(browser.url).toBe("http://localhost:5173");
    expect(browser.dependsOn).toEqual([server.id]);
  });

  it("prefers tauri dev and never opens a browser for a desktop app", () => {
    const e = env(
      [
        comp({
          scripts: [
            {
              name: "dev",
              command: "npm run dev",
              kind: "dev",
              source: "package.json",
            },
            {
              name: "tauri dev",
              command: "npm run tauri dev",
              kind: "dev",
              source: "package.json",
            },
          ],
          defaultPort: 5173,
        }),
      ],
      "desktop",
    );
    const [dev] = profileTemplates(e);
    expect(dev.steps.map((s) => s.command)).toEqual(["npm run tauri dev"]);
  });

  it("builds a check profile from lint and test scripts, in sequence", () => {
    const e = env([
      comp({
        scripts: [
          {
            name: "lint",
            command: "npm run lint",
            kind: "lint",
            source: "package.json",
          },
          {
            name: "test",
            command: "npm run test",
            kind: "test",
            source: "package.json",
          },
        ],
      }),
    ]);
    const check = profileTemplates(e).find((p) => p.name === "Vérifier")!;
    expect(check.steps.map((s) => s.kind)).toEqual(["task", "task"]);
    expect(check.steps[1].dependsOn).toEqual([check.steps[0].id]);
  });

  it("proposes nothing when there is nothing to run", () => {
    expect(profileTemplates(env([comp({})]))).toEqual([]);
  });
});

describe("runs", () => {
  const run: ProcessRun = {
    id: "r",
    projectId: "p",
    profileId: null,
    name: "build",
    command: "npm run build",
    cwd: "",
    kind: "build",
    pid: 1,
    status: "failed",
    exitCode: 2,
    port: null,
    outputDir: null,
    startedAt: "2026-12-03T10:00:00.000Z",
    endedAt: "2026-12-03T10:01:05.000Z",
    restarts: 0,
  };
  it("measures a finished run", () => {
    expect(runDuration(run)).toBe(65);
  });
  it("asks the assistant to separate facts from hypotheses", () => {
    const p = failurePrompt(run, [
      { err: true, text: "error TS2304: Cannot find name 'foo'." },
      { err: false, text: "ok" },
    ]);
    expect(p).toContain("npm run build");
    expect(p).toContain("code 2");
    expect(p).toContain("Cannot find name");
    expect(p).toMatch(/hypoth/i);
  });
});

import { deployFailurePrompt, deployStateLabel } from "./devenv";

describe("deployments", () => {
  it("only claims success on a confirmed ready state", () => {
    expect(deployStateLabel("ready", "vercel", "READY")).toBe(
      "En ligne (confirmé par Vercel)",
    );
    expect(deployStateLabel("building", "vercel", "BUILDING")).toBe("En cours");
    expect(deployStateLabel("unknown", "netlify", "weird")).toBe(
      "État « weird » non reconnu",
    );
  });
  it("gives the assistant only what the provider reported", () => {
    const p = deployFailurePrompt({
      provider: "netlify",
      rawState: "error",
      error: "exit code 2",
      message: null,
      branch: "main",
      environment: "production",
      dashboardUrl: null,
    });
    expect(p).toContain("Netlify signale l'état « error »");
    expect(p).toContain("exit code 2");
    expect(p).toContain("hypothèses");
  });
});
