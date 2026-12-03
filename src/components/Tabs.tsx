import { useLayoutEffect, useRef, useState, type ReactNode } from "react";

export interface TabDef<K extends string> {
  key: K;
  label: string;
  icon?: ReactNode;
}

interface Props<K extends string> {
  tabs: TabDef<K>[];
  value: K;
  onChange: (key: K) => void;
  label: string;
}

/** Segmented control with a sliding glass indicator. */
export function Tabs<K extends string>({
  tabs,
  value,
  onChange,
  label,
}: Props<K>) {
  const ref = useRef<HTMLDivElement>(null);
  const [indicator, setIndicator] = useState({ left: 3, width: 0 });

  useLayoutEffect(() => {
    const update = () => {
      const btn = ref.current?.querySelector<HTMLElement>(
        `[data-key="${value}"]`,
      );
      if (btn) {
        setIndicator({ left: btn.offsetLeft, width: btn.offsetWidth });
        const box = ref.current!;
        if (
          btn.offsetLeft < box.scrollLeft ||
          btn.offsetLeft + btn.offsetWidth > box.scrollLeft + box.clientWidth
        ) {
          box.scrollTo({ left: btn.offsetLeft - 12 });
        }
      }
    };
    update();
    const ro = new ResizeObserver(update);
    if (ref.current) ro.observe(ref.current);
    return () => ro.disconnect();
  }, [value, tabs.length]);

  return (
    <div ref={ref} className="tabs" role="tablist" aria-label={label}>
      <span className="tabs__indicator" style={indicator} />
      {tabs.map((t) => (
        <button
          key={t.key}
          data-key={t.key}
          role="tab"
          aria-selected={t.key === value}
          className="tabs__btn"
          onClick={() => onChange(t.key)}
          onKeyDown={(e) => {
            const i = tabs.findIndex((x) => x.key === value);
            if (e.key === "ArrowRight")
              onChange(tabs[(i + 1) % tabs.length].key);
            if (e.key === "ArrowLeft")
              onChange(tabs[(i - 1 + tabs.length) % tabs.length].key);
          }}
        >
          {t.icon}
          {t.label}
        </button>
      ))}
    </div>
  );
}
