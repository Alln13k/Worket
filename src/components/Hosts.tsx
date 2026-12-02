// Global overlays: toasts and the confirmation dialog.
import { AlertCircle, CheckCircle2, Info } from "lucide-react";
import { useUi } from "@/app/store";
import { Button } from "./Button";
import { Dialog } from "./Dialog";

export function ToastHost() {
  const toasts = useUi((s) => s.toasts);
  const dismiss = useUi((s) => s.dismissToast);
  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast toast--${t.kind} glass glass--thick`}>
          {t.kind === "error" ? <AlertCircle /> : t.kind === "success" ? <CheckCircle2 /> : <Info />}
          <div className="toast__body">
            <div>{t.message}</div>
            {t.action && (
              <Button
                size="sm"
                className="toast__action"
                onClick={() => {
                  dismiss(t.id);
                  t.action!.run();
                }}
              >
                {t.action.label}
              </Button>
            )}
          </div>
        </div>
      ))}
    </div>
  );
}

export function ConfirmHost() {
  const req = useUi((s) => s.confirm);
  const set = useUi((s) => s.setConfirm);
  const close = (ok: boolean) => {
    req?.resolve(ok);
    set(null);
  };
  return (
    <Dialog
      open={!!req}
      onClose={() => close(false)}
      title={req?.title ?? ""}
      footer={
        <>
          <Button variant="ghost" onClick={() => close(false)}>
            Annuler
          </Button>
          <Button variant={req?.danger ? "danger" : "primary"} onClick={() => close(true)} autoFocus>
            {req?.confirmLabel}
          </Button>
        </>
      }
    >
      <p className="muted">{req?.message}</p>
    </Dialog>
  );
}
