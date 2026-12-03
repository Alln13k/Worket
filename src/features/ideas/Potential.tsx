// Three small bars rating an idea's potential (0 = not rated).
import { POTENTIAL_LABELS } from "@/lib/ideas";

export function Potential({
  value,
  onChange,
}: {
  value: number;
  onChange?: (v: number) => void;
}) {
  const bars = [1, 2, 3];
  if (!onChange) {
    return (
      <span
        className={`potential potential--${value}`}
        title={`Potentiel : ${POTENTIAL_LABELS[value]}`}
        aria-label={`Potentiel : ${POTENTIAL_LABELS[value]}`}
      >
        {bars.map((b) => (
          <i key={b} className={b <= value ? "on" : ""} />
        ))}
      </span>
    );
  }
  return (
    <span
      className={`potential potential--edit potential--${value}`}
      role="radiogroup"
      aria-label="Potentiel"
    >
      {bars.map((b) => (
        <button
          type="button"
          key={b}
          role="radio"
          aria-checked={value === b}
          aria-label={POTENTIAL_LABELS[b]}
          title={`${POTENTIAL_LABELS[b]}${value === b ? " (cliquer pour retirer)" : ""}`}
          className={b <= value ? "on" : ""}
          onClick={() => onChange(value === b ? 0 : b)}
        />
      ))}
    </span>
  );
}
