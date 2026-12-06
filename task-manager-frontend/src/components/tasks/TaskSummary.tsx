import type { TaskStats } from "../../types/task";
import { Card } from "../ui";

export interface TaskSummaryProps {
  stats: TaskStats | null;
  loading: boolean;
}

const summaryItems: Array<{
  key: keyof TaskStats;
  label: string;
}> = [
  { key: "total_tasks", label: "Total tasks" },
  { key: "completed_tasks", label: "Completed tasks" },
  { key: "pending_tasks", label: "Pending tasks" },
];

export default function TaskSummary({ stats, loading }: TaskSummaryProps) {
  return (
    <section aria-labelledby="task-summary-heading" className="space-y-3">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h2
          id="task-summary-heading"
          className="text-sm font-semibold text-slate-700 dark:text-slate-200"
        >
          Task overview
        </h2>

        <p className="text-xs text-slate-500 dark:text-slate-400">Across all your tasks</p>
      </div>

      <div className="grid gap-4 sm:grid-cols-3" aria-busy={loading || undefined}>
        {summaryItems.map((item) => (
          <Card key={item.key}>
            <p className="text-sm text-slate-500 dark:text-slate-400">{item.label}</p>

            {loading && !stats ? (
              <div className="mt-2 h-8 w-20 animate-pulse rounded bg-slate-200 dark:bg-slate-700" />
            ) : (
              <p className="mt-2 text-2xl font-bold text-slate-900 dark:text-slate-100">
                {stats ? stats[item.key].toLocaleString() : "--"}
              </p>
            )}
          </Card>
        ))}
      </div>
    </section>
  );
}
