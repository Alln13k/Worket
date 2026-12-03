import { NavLink, useMatch } from "react-router-dom";
import { FolderKanban, Home, Plus, Search, Settings as SettingsIcon } from "lucide-react";
import { useProjects, useSettings } from "@/lib/queries";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import { Button } from "@/components/Button";
import { UpdateBanner } from "@/features/updater/UpdateBanner";
import { useUi } from "./store";
import { WindowControls } from "./WindowControls";
import icon from "../../assets/icon.svg";

export function Sidebar() {
  const { data: pinned = [] } = useProjects({ pinned: true });
  const { data: all = [] } = useProjects();
  const sessions = useUi((s) => s.sessions);
  const setPaletteOpen = useUi((s) => s.setPaletteOpen);
  const setCreateOpen = useUi((s) => s.setCreateOpen);
  const match = useMatch("/projects/:id");
  const live = all.filter((p) => sessions[p.id] && !p.pinned);
  const { data: settings } = useSettings();
  const mac = (settings?.windowControls ?? "mac") === "mac";

  return (
    <aside className="sidebar glass glass--thin">
      {mac && (
        <div className="titlebar" data-tauri-drag-region>
          <WindowControls />
        </div>
      )}
      <div className="brand" data-tauri-drag-region>
        <img src={icon} alt="" />
        WORKET
      </div>
      <button className="search-trigger" onClick={() => setPaletteOpen(true)}>
        <Search />
        <span>Rechercher</span>
        <span className="kbd">Ctrl</span>
        <span className="kbd">K</span>
      </button>
      <nav className="nav" aria-label="Navigation principale">
        <NavLink to="/" end>
          <Home /> Accueil
        </NavLink>
        <NavLink to="/projects" end>
          <FolderKanban /> Projets
        </NavLink>
      </nav>

      {(pinned.length > 0 || live.length > 0) && (
        <div className="sidebar__group">
          {live.length > 0 && (
            <>
              <div className="sidebar__label">En cours</div>
              {live.map((p) => (
                <NavLink key={p.id} to={`/projects/${p.id}`} className="nav-project">
                  <ProjectGlyph project={p} size="sm" />
                  <span className="truncate">{p.name}</span>
                  <span className="live-dot" title="Session en cours" />
                </NavLink>
              ))}
            </>
          )}
          {pinned.length > 0 && (
            <>
              <div className="sidebar__label" style={{ marginTop: live.length ? 12 : 0 }}>
                Épinglés
              </div>
              {pinned.map((p) => (
                <NavLink
                  key={p.id}
                  to={`/projects/${p.id}`}
                  className={`nav-project ${match?.params.id === p.id ? "active" : ""}`}
                >
                  <ProjectGlyph project={p} size="sm" />
                  <span className="truncate">{p.name}</span>
                  {sessions[p.id] && <span className="live-dot" title="Session en cours" />}
                </NavLink>
              ))}
            </>
          )}
        </div>
      )}

      <div className="sidebar__foot">
        <UpdateBanner />
        <Button variant="primary" icon={<Plus />} onClick={() => setCreateOpen(true)}>
          Nouveau projet
        </Button>
        <nav className="nav">
          <NavLink to="/settings">
            <SettingsIcon /> Réglages
          </NavLink>
        </nav>
      </div>
    </aside>
  );
}
