import { statusLabel } from "@/lib/format";

export function StatusPill({ status }: { status: string }) {
  return (
    <span className={`pill pill--${status}`}>
      <span className="pill__dot" />
      {statusLabel(status)}
    </span>
  );
}
