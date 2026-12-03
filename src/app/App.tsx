import { useEffect } from "react";
import {
  createHashRouter,
  Outlet,
  RouterProvider,
  useNavigate,
} from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { ConfirmHost, ToastHost } from "@/components/Hosts";
import { Dashboard } from "@/features/dashboard/Dashboard";
import { ProjectsPage } from "@/features/projects/ProjectsPage";
import { ProjectDialog } from "@/features/projects/ProjectDialog";
import { WorkspacePage } from "@/features/workspace/WorkspacePage";
import { SettingsPage } from "@/features/settings/SettingsPage";
import { CommandPalette } from "@/features/search/CommandPalette";
import { CloseGuard } from "@/features/sessions/CloseGuard";
import { AssistantPanel } from "@/features/assistant/AssistantPanel";
import { MyWorkPage } from "@/features/tasks/MyWorkPage";
import { QuickTaskDialog } from "@/features/tasks/QuickTaskDialog";
import { TaskDetail } from "@/features/tasks/TaskDetail";
import { IdeasPage } from "@/features/ideas/IdeasPage";
import { ProcessesPage } from "@/features/dev/ProcessesPage";
import { SnippetsPage } from "@/features/snippets/SnippetsPage";
import { GraphPage } from "@/features/graph/GraphPage";
import { QuickIdeaDialog } from "@/features/ideas/QuickIdea";
import { Sidebar } from "./Sidebar";
import { useUi } from "./store";
import { useAppearance } from "./useAppearance";
import { startRunnerSync } from "@/lib/runnerStore";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: { retry: false, refetchOnWindowFocus: true, staleTime: 5_000 },
  },
});

function useShortcuts() {
  const navigate = useNavigate();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const ui = useUi.getState();
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        const m = /^#\/projects\/([^/?]+)/.exec(window.location.hash);
        ui.setQuickTask({ projectId: m ? decodeURIComponent(m[1]) : null });
      } else if (e.ctrlKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        ui.setPaletteOpen(!ui.paletteOpen);
      } else if (e.ctrlKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        ui.setCreateOpen(true);
      } else if (e.ctrlKey && e.key.toLowerCase() === "j") {
        e.preventDefault();
        ui.setAssistantOpen(!ui.assistantOpen);
      } else if (e.ctrlKey && e.key === ",") {
        e.preventDefault();
        navigate("/settings");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);
}

function useRunnerSync() {
  useEffect(
    () =>
      startRunnerSync((run) => {
        if (!run.endedAt) return;
        queryClient.invalidateQueries({ queryKey: ["runs", run.projectId] });
        queryClient.invalidateQueries({
          queryKey: ["activity", run.projectId],
        });
      }),
    [],
  );
}

function Shell() {
  useAppearance();
  useShortcuts();
  useRunnerSync();
  const createOpen = useUi((s) => s.createOpen);
  const setCreateOpen = useUi((s) => s.setCreateOpen);
  const assistantOpen = useUi((s) => s.assistantOpen);
  const openTask = useUi((s) => s.openTask);
  const setOpenTask = useUi((s) => s.setOpenTask);
  const navigate = useNavigate();
  return (
    <>
      <div className="horizon" />
      <div
        className={`shell ${assistantOpen ? "shell--assistant" : ""}`}
        data-tauri-drag-region
      >
        <Sidebar />
        <main className="stage glass glass--thin">
          <div className="stage__drag" data-tauri-drag-region />
          <div className="stage__scroll">
            <Outlet />
          </div>
        </main>
        <AssistantPanel />
      </div>
      <ProjectDialog
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        onSaved={(p) => navigate(`/projects/${p.id}`)}
      />
      <CommandPalette />
      <QuickTaskDialog />
      <QuickIdeaDialog />
      <TaskDetail taskId={openTask} onClose={() => setOpenTask(null)} />
      <CloseGuard />
      <ToastHost />
      <ConfirmHost />
    </>
  );
}

const router = createHashRouter([
  {
    element: <Shell />,
    children: [
      { path: "/", element: <Dashboard /> },
      { path: "/work", element: <MyWorkPage /> },
      { path: "/projects", element: <ProjectsPage /> },
      { path: "/ideas", element: <IdeasPage /> },
      { path: "/processes", element: <ProcessesPage /> },
      { path: "/snippets", element: <SnippetsPage /> },
      { path: "/graph", element: <GraphPage /> },
      { path: "/projects/:id", element: <WorkspacePage /> },
      { path: "/settings", element: <SettingsPage /> },
    ],
  },
]);

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
}
