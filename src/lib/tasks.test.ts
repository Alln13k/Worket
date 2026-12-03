import { describe, expect, it } from "vitest";
import {
  dueLabel,
  dueState,
  groupMyWork,
  isoDay,
  parseQuickTask,
  projectHealth,
} from "./tasks";
import type { Task } from "./types";

// Thursday 3 December 2026, 10:00 local time.
const NOW = new Date(2026, 11, 3, 10, 0);

function task(over: Partial<Task>): Task {
  return {
    id: Math.random().toString(36),
    projectId: null,
    projectName: null,
    parentId: null,
    title: "t",
    notes: null,
    status: "todo",
    priority: "normal",
    dueDate: null,
    startDate: null,
    recurrence: null,
    estimateMin: null,
    spentSecs: 0,
    timerStartedAt: null,
    dependsOn: null,
    blocked: false,
    tags: [],
    position: 1,
    subtasksTotal: 0,
    subtasksDone: 0,
    createdAt: "2026-12-01T09:00:00.000Z",
    updatedAt: "2026-12-01T09:00:00.000Z",
    completedAt: null,
    ...over,
  };
}

describe("due dates", () => {
  it("formats the local day", () => {
    expect(isoDay(NOW)).toBe("2026-12-03");
  });
  it("classifies", () => {
    expect(dueState("2026-12-02", NOW)).toBe("overdue");
    expect(dueState("2026-12-03", NOW)).toBe("today");
    expect(dueState("2026-12-05", NOW)).toBe("soon");
    expect(dueState("2026-12-20", NOW)).toBe("later");
    expect(dueState(null, NOW)).toBeNull();
  });
  it("labels", () => {
    expect(dueLabel("2026-12-03", NOW)).toBe("Aujourd'hui");
    expect(dueLabel("2026-12-04", NOW)).toBe("Demain");
    expect(dueLabel("2026-12-02", NOW)).toBe("Hier");
    expect(dueLabel("2026-11-28", NOW)).toBe("En retard de 5 j");
    expect(dueLabel("2026-12-08", NOW)).toBe("mar. 8 déc.");
    expect(dueLabel("2027-01-15", NOW)).toBe("ven. 15 janv. 2027");
  });
});

describe("My Work groups", () => {
  it("buckets by due date and keeps empty groups out", () => {
    const groups = groupMyWork(
      [
        task({ title: "late", dueDate: "2026-12-01" }),
        task({ title: "now", dueDate: "2026-12-03" }),
        task({ title: "week", dueDate: "2026-12-09" }),
        task({ title: "far", dueDate: "2027-02-01" }),
        task({ title: "free" }),
      ],
      NOW,
    );
    expect(groups.map((g) => [g.key, g.tasks.map((t) => t.title)])).toEqual([
      ["overdue", ["late"]],
      ["today", ["now"]],
      ["week", ["week"]],
      ["later", ["far"]],
      ["none", ["free"]],
    ]);
    expect(
      groupMyWork([task({ title: "free" })], NOW).map((g) => g.key),
    ).toEqual(["none"]);
  });
  it("puts what is in progress first in its group", () => {
    const [g] = groupMyWork(
      [task({ title: "a" }), task({ title: "b", status: "doing" })],
      NOW,
    );
    expect(g.tasks.map((t) => t.title)).toEqual(["b", "a"]);
  });
});

describe("quick add", () => {
  it("reads priority, date and tags out of the title", () => {
    expect(parseQuickTask("Écrire la doc !haute demain #doc #v1", NOW)).toEqual(
      {
        title: "Écrire la doc",
        priority: "high",
        dueDate: "2026-12-04",
        tags: ["doc", "v1"],
      },
    );
  });
  it("understands weekdays, day/month and today", () => {
    expect(parseQuickTask("Appel lundi", NOW).dueDate).toBe("2026-12-07");
    expect(parseQuickTask("Appel jeudi", NOW).dueDate).toBe("2026-12-10");
    expect(parseQuickTask("Payer 15/01", NOW).dueDate).toBe("2027-01-15");
    expect(parseQuickTask("Payer 24/12", NOW).dueDate).toBe("2026-12-24");
    expect(parseQuickTask("Ranger aujourd'hui !!", NOW)).toMatchObject({
      title: "Ranger",
      dueDate: "2026-12-03",
      priority: "critical",
    });
  });
  it("leaves ordinary text alone", () => {
    expect(parseQuickTask("Lire le chapitre 3/4 du livre", NOW)).toEqual({
      title: "Lire le chapitre 3/4 du livre",
      priority: null,
      dueDate: null,
      tags: [],
    });
    expect(parseQuickTask("#tag", NOW).title).toBe("#tag");
  });
});

describe("project health", () => {
  it("is calm without signals and warns on overdue work or a passed deadline", () => {
    const base = {
      tasksTotal: 4,
      tasksDone: 1,
      tasksOverdue: 0,
      deadline: null,
      status: "active",
      lastOpenedAt: "2026-12-02T10:00:00Z",
      createdAt: "2026-11-01T10:00:00Z",
    } as const;
    expect(projectHealth(base, NOW).level).toBe("good");
    expect(projectHealth({ ...base, tasksOverdue: 2 }, NOW)).toMatchObject({
      level: "warn",
    });
    expect(
      projectHealth({ ...base, deadline: "2026-12-01" }, NOW),
    ).toMatchObject({ level: "risk" });
    expect(
      projectHealth({ ...base, lastOpenedAt: "2026-10-01T10:00:00Z" }, NOW),
    ).toMatchObject({ level: "idle" });
  });
});
