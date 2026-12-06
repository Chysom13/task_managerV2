import type { ComponentType } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Clock3,
  ListTodo,
  Loader2,
  RefreshCw,
} from "lucide-react";

import type { TaskStats } from "../../types/task";
import { Button, Card } from "../ui";

interface StatConfig {
  title: string;
  description: string;
  icon: ComponentType<{ size?: number; "aria-hidden"?: boolean | "true" | "false" }>;
  color: string;
  getValue: (stats: TaskStats) => number;
}

const statisticsConfig: StatConfig[] = [
  {
    title: "Total Tasks",
    description: "All tasks in your workspace",
    icon: ListTodo,
    color: "bg-blue-100 text-blue-600",
    getValue: (stats) => stats.total_tasks,
  },
  {
    title: "Completed Tasks",
    description: "Tasks you have finished",
    icon: CheckCircle2,
    color: "bg-green-100 text-green-600",
    getValue: (stats) => stats.completed_tasks,
  },
  {
    title: "Pending Tasks",
    description: "Tasks still waiting on you",
    icon: Clock3,
    color: "bg-amber-100 text-amber-600",
    getValue: (stats) => stats.pending_tasks,
  },
  {
    title: "High Priority Tasks",
    description: "Tasks marked as high priority",
    icon: AlertCircle,
    color: "bg-red-100 text-red-600",
    getValue: (stats) => stats.high_priority_tasks,
  },
];

export interface DashboardStatsProps {
  stats: TaskStats | null;
  loading: boolean;
  error: string;
  onRetry: () => void;
}

export default function DashboardStats({
  stats,
  loading,
  error,
  onRetry,
}: DashboardStatsProps) {
  const refreshing = loading && stats !== null;

  return (
    <section aria-labelledby="dashboard-stats-heading" className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2
          id="dashboard-stats-heading"
          className="text-sm font-semibold text-slate-700 dark:text-slate-200"
        >
          Statistics
        </h2>

        {refreshing && (
          <span
            role="status"
            className="flex items-center gap-2 text-xs font-medium text-slate-500 dark:text-slate-400"
          >
            <Loader2 size={14} className="animate-spin" aria-hidden="true" />
            Updating...
          </span>
        )}
      </div>

      {error && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-500/30 dark:bg-red-500/10 dark:text-red-300"
        >
          <div className="flex min-w-0 items-center gap-2">
            <AlertCircle size={18} aria-hidden="true" className="shrink-0" />
            <span className="break-words">{error}</span>
          </div>

          <Button
            size="sm"
            variant="secondary"
            onClick={onRetry}
            loading={loading}
            loadingText="Retrying..."
            leftIcon={<RefreshCw size={14} aria-hidden="true" />}
          >
            Retry
          </Button>
        </div>
      )}

      <div className="grid gap-5 sm:grid-cols-2 xl:grid-cols-4">
        {statisticsConfig.map((stat) => {
          const Icon = stat.icon;
          const value = stats ? stat.getValue(stats) : null;

          return (
            <Card key={stat.title}>
              <div className="flex items-center">
                <div
                  className={`flex h-11 w-11 items-center justify-center rounded-lg ${stat.color}`}
                >
                  <Icon size={22} aria-hidden="true" />
                </div>
              </div>

              <p className="mt-5 text-sm text-slate-500 dark:text-slate-400">
                {stat.title}
              </p>

              <div className="mt-1 text-2xl font-bold text-slate-900 dark:text-slate-100">
                {loading && stats === null ? (
                  <span className="block h-8 w-20 animate-pulse rounded-md bg-slate-200 dark:bg-slate-700" />
                ) : value === null ? (
                  <span className="text-slate-500 dark:text-slate-400">--</span>
                ) : (
                  value.toLocaleString()
                )}
              </div>

              <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                {stat.description}
              </p>
            </Card>
          );
        })}
      </div>
    </section>
  );
}
