import { describe, expect, test } from "vitest";
import {
  relativeTime,
  dayPhrase,
  formatDuration,
  formatBytes,
  greeting,
  activityLabel,
  fileName,
  dirName,
} from "./format";

const now = new Date("2026-12-02T15:00:00");

describe("relativeTime", () => {
  test("recent moments", () => {
    expect(relativeTime("2026-12-02T14:59:40", now)).toBe("à l'instant");
    expect(relativeTime("2026-12-02T14:55:00", now)).toBe("il y a 5 min");
    expect(relativeTime("2026-12-02T12:00:00", now)).toBe("il y a 3 h");
  });
  test("days and older", () => {
    expect(relativeTime("2026-12-01T18:00:00", now)).toBe("hier");
    expect(relativeTime("2026-11-28T10:00:00", now)).toBe("il y a 4 jours");
    expect(relativeTime("2026-10-02T10:00:00", now)).toBe("le 2 oct. 2026");
  });
});

describe("dayPhrase", () => {
  test("names the day naturally", () => {
    expect(dayPhrase("2026-12-02T09:00:00", now)).toBe("aujourd'hui");
    expect(dayPhrase("2026-12-01T22:00:00", now)).toBe("hier");
    expect(dayPhrase("2026-11-29T10:00:00", now)).toBe("il y a 3 jours");
    expect(dayPhrase("2026-11-10T10:00:00", now)).toBe("le 10 nov.");
  });
});

test("formatDuration", () => {
  expect(formatDuration(30)).toBe("moins d'une minute");
  expect(formatDuration(60 * 42)).toBe("42 min");
  expect(formatDuration(3600 + 60 * 5)).toBe("1 h 05");
  expect(formatDuration(3600 * 3)).toBe("3 h");
});

test("formatBytes", () => {
  expect(formatBytes(512)).toBe("512 o");
  expect(formatBytes(2048)).toBe("2 Ko");
  expect(formatBytes(5 * 1024 * 1024)).toBe("5 Mo");
});

test("greeting follows the hour", () => {
  expect(greeting(new Date("2026-12-02T07:00:00"))).toBe("Bonjour");
  expect(greeting(new Date("2026-12-02T19:30:00"))).toBe("Bonsoir");
  expect(greeting(new Date("2026-12-02T02:00:00"))).toBe("Bonsoir");
});

test("activityLabel", () => {
  expect(
    activityLabel({ kind: "file_modified", path: "src/a.rs", detail: null }),
  ).toBe("a.rs modifié");
  expect(
    activityLabel({ kind: "file_renamed", path: "b.rs", detail: "a.rs" }),
  ).toBe("a.rs renommé en b.rs");
  expect(
    activityLabel({ kind: "opened_in_app", path: null, detail: "VS Code" }),
  ).toBe("Ouvert dans VS Code");
  expect(
    activityLabel({ kind: "command_failed", path: null, detail: "build" }),
  ).toBe("Échec : build");
  expect(
    activityLabel({ kind: "unknown_kind", path: null, detail: null }),
  ).toBe("unknown_kind");
});

test("path helpers", () => {
  expect(fileName("src/lib/a.ts")).toBe("a.ts");
  expect(dirName("src/lib/a.ts")).toBe("src/lib");
  expect(dirName("a.ts")).toBe("");
});
