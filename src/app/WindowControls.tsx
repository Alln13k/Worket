// macOS-style traffic lights: close, minimize, full screen. Shown when the native title bar is off.
import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

export function WindowControls() {
  const [focused, setFocused] = useState(true);
  const [fullscreen, setFullscreen] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    const offs: (() => void)[] = [];
    win
      .isFullscreen()
      .then(setFullscreen)
      .catch(() => {});
    win
      .onFocusChanged(({ payload }) => setFocused(payload))
      .then((u) => offs.push(u))
      .catch(() => {});
    win
      .onResized(() =>
        win
          .isFullscreen()
          .then(setFullscreen)
          .catch(() => {}),
      )
      .then((u) => offs.push(u))
      .catch(() => {});
    return () => offs.forEach((u) => u());
  }, []);

  const win = () => getCurrentWindow();
  return (
    <div
      className={`traffic ${focused ? "" : "traffic--blurred"}`}
      role="group"
      aria-label="Fenêtre"
    >
      {/* close() goes through CloseGuard, which asks for a session summary first */}
      <button
        className="traffic__btn traffic__btn--close"
        aria-label="Fermer"
        onClick={() => win().close()}
      >
        <svg viewBox="0 0 12 12" aria-hidden>
          <path d="M3.5 3.5l5 5M8.5 3.5l-5 5" />
        </svg>
      </button>
      <button
        className="traffic__btn traffic__btn--min"
        aria-label="Réduire"
        onClick={() => win().minimize()}
      >
        <svg viewBox="0 0 12 12" aria-hidden>
          <path d="M3 6h6" />
        </svg>
      </button>
      <button
        className="traffic__btn traffic__btn--full"
        aria-label={fullscreen ? "Quitter le plein écran" : "Plein écran"}
        onClick={async () => {
          const next = !fullscreen;
          await win().setFullscreen(next);
          setFullscreen(next);
        }}
      >
        <svg viewBox="0 0 12 12" aria-hidden>
          {fullscreen ? (
            <path
              className="fill"
              d="M6.6 5.4V2.6L9.4 5.4ZM5.4 6.6V9.4L2.6 6.6Z"
            />
          ) : (
            <path
              className="fill"
              d="M3.4 8.6V4.3L7.7 8.6ZM8.6 3.4V7.7L4.3 3.4Z"
            />
          )}
        </svg>
      </button>
    </div>
  );
}
