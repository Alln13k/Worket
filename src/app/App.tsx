import { useEffect } from "react";
import { createHashRouter, Outlet, RouterProvider, useNavigate } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import { useSettings } from "@/lib/queries";
import { ConfirmHost, ToastHost } from "@/components/Hosts";
import { Dashboard } from "@/features/dashboard/Dashboard";
import { ProjectsPage } from "@/features/projects/ProjectsPage";
import { ProjectDialog } from "@/features/projects/ProjectDialog";
import { WorkspacePage } from "@/features/workspace/WorkspacePage";
import { SettingsPage } from "@/features/settings/SettingsPage";
import { CommandPalette } from "@/features/search/CommandPalette";
import { CloseGuard } from "@/features/sessions/CloseGuard";
import { Sidebar } from "./Sidebar";
import { useUi } from "./store";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: { retry: false, refetchOnWindowFocus: true, staleTime: 5_000 },
  },
});

function useAppearance() {
  const { data: settings } = useSettings();
  useEffect(() => {
    const root = document.documentElement;
    if (!settings || settings.theme === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", settings.theme);
    root.setAttribute("data-transparency", settings?.reduceTransparency ? "reduced" : "normal");
  }, [settings]);
  useEffect(() => {
    ipc
      .windowMaterial()
      .then((m) => document.documentElement.setAttribute("data-material", m))
      .catch(() => document.documentElement.setAttribute("data-material", "none"));
  }, []);
}

function useShortcuts() {
  const navigate = useNavigate();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const ui = useUi.getState();
      if (e.ctrlKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        ui.setPaletteOpen(!ui.paletteOpen);
      } else if (e.ctrlKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        ui.setCreateOpen(true);
      } else if (e.ctrlKey && e.key === ",") {
        e.preventDefault();
        navigate("/settings");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);
}

function Shell() {
  useAppearance();
  useShortcuts();
  const createOpen = useUi((s) => s.createOpen);
  const setCreateOpen = useUi((s) => s.setCreateOpen);
  const navigate = useNavigate();
  return (
    <>
      <div className="horizon" />
      <div className="shell">
        <Sidebar />
        <main className="stage glass glass--thin">
          <div className="stage__scroll">
            <Outlet />
          </div>
        </main>
      </div>
      <ProjectDialog
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        onSaved={(p) => navigate(`/projects/${p.id}`)}
      />
      <CommandPalette />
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
      { path: "/projects", element: <ProjectsPage /> },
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
