import { useInfiniteQuery } from "@tanstack/react-query";
import { Activity } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk } from "@/lib/queries";
import { activityLabel, dayPhrase, timeOfDay } from "@/lib/format";
import { Button } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import type { ActivityEvent } from "@/lib/types";

const PAGE = 60;

export function ActivityTab({ projectId }: { projectId: string }) {
  const q = useInfiniteQuery({
    queryKey: qk.activity(projectId),
    queryFn: ({ pageParam }) => ipc.activityList(projectId, pageParam, PAGE),
    initialPageParam: undefined as number | undefined,
    getNextPageParam: (last) =>
      last.length === PAGE ? last[last.length - 1].id : undefined,
  });
  const events = q.data?.pages.flat() ?? [];
  if (q.isLoading) return <div className="spinner" />;
  if (events.length === 0) {
    return (
      <EmptyState icon={<Activity />} title="Pas encore d'activité">
        Sessions, fichiers créés ou modifiés, notes et objectifs s'afficheront
        ici, sans le bruit des dossiers techniques.
      </EmptyState>
    );
  }

  const groups: { day: string; items: ActivityEvent[] }[] = [];
  for (const e of events) {
    const day = dayPhrase(e.createdAt);
    const g = groups[groups.length - 1];
    if (g && g.day === day) g.items.push(e);
    else groups.push({ day, items: [e] });
  }

  return (
    <div className="timeline">
      {groups.map((g) => (
        <section key={g.day + g.items[0].id} className="timeline__day">
          <h3 className="timeline__label">
            {g.day.charAt(0).toUpperCase() + g.day.slice(1)}
          </h3>
          <ol>
            {g.items.map((e) => (
              <li
                key={e.id}
                className={`timeline__item timeline__item--${e.kind.split("_")[0]}`}
              >
                <span className="timeline__time">{timeOfDay(e.createdAt)}</span>
                <span className="timeline__dot" />
                <span className="timeline__text">{activityLabel(e)}</span>
              </li>
            ))}
          </ol>
        </section>
      ))}
      {q.hasNextPage && (
        <Button
          variant="ghost"
          onClick={() => q.fetchNextPage()}
          disabled={q.isFetchingNextPage}
        >
          Plus ancien
        </Button>
      )}
    </div>
  );
}
