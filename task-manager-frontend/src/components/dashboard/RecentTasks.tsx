import { ListTodo, Plus } from "lucide-react";

import type { Task } from "../../types/task";
import { Badge, Button, Card, EmptyState, ErrorState, Spinner } from "../ui";

export interface RecentTasksProps {
  tasks: Task[];
  loading: boolean;
  error: string;
  onRetry: () => void;
  onViewAll: () => void;
}

const SKELETON_ROWS = 5;

export default function RecentTasks({
  tasks,
  loading,
  error,
  onRetry,
  onViewAll,
}: RecentTasksProps) {
  const showSkeletons = loading && tasks.length === 0;
  const refreshing = loading && tasks.length > 0;

  return (
    <Card
      title="Recent Tasks"
      description={refreshing ? "Updating recent tasks…" : "Your latest tasks"}
      headerAction={
        refreshing ? (
          <span
            role="status"
            className="flex items-center gap-2 text-xs font-medium text-slate-500 dark:text-slate-400"
          >
            <Spinner size="sm" label={null} />
            Updating…
          </span>
        ) : (
          <Button variant="ghost" size="sm" onClick={onViewAll}>
            View all
          </Button>
        )
      }
      padding="none"
      className="overflow-hidden"
    >
      {error && tasks.length > 0 && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 border-b border-red-100 bg-red-50 px-6 py-3 text-sm text-red-700 dark:border-red-500/20 dark:bg-red-500/10 dark:text-red-300"
        >
          <span className="min-w-0 break-words">{error}</span>

          <Button
            size="sm"
            variant="secondary"
            onClick={onRetry}
            loading={loading}
            loadingText="Retrying..."
          >
            Retry
          </Button>
        </div>
      )}

      {showSkeletons ? (
        <div role="status" aria-busy="true" aria-label="Loading recent tasks">
          <div className="hidden overflow-x-auto md:block">
            <table className="w-full min-w-[650px] text-left text-sm">
              <thead className="bg-slate-50 text-xs uppercase text-slate-500 dark:bg-slate-900/60 dark:text-slate-400">
                <tr>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Task
                  </th>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Priority
                  </th>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Status
                  </th>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Task ID
                  </th>
                </tr>
              </thead>

              <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                {Array.from({ length: SKELETON_ROWS }).map((_, index) => (
                  <tr
                    key={`recent-skeleton-${index}`}
                    className="animate-pulse"
                  >
                    <td className="px-6 py-4">
                      <div className="h-4 w-40 max-w-full rounded bg-slate-200 dark:bg-slate-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-6 w-16 rounded-full bg-slate-200 dark:bg-slate-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-6 w-20 rounded-full bg-slate-200 dark:bg-slate-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-12 rounded bg-slate-200 dark:bg-slate-700" />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <ul className="divide-y divide-slate-100 md:hidden dark:divide-slate-800">
            {Array.from({ length: SKELETON_ROWS }).map((_, index) => (
              <li
                key={`recent-mobile-skeleton-${index}`}
                className="animate-pulse p-4"
              >
                <div className="h-4 w-3/4 rounded bg-slate-200 dark:bg-slate-700" />
                <div className="mt-3 flex gap-2">
                  <div className="h-6 w-16 rounded-full bg-slate-200 dark:bg-slate-700" />
                  <div className="h-6 w-20 rounded-full bg-slate-200 dark:bg-slate-700" />
                </div>
                <div className="mt-3 h-4 w-12 rounded bg-slate-200 dark:bg-slate-700" />
              </li>
            ))}
          </ul>
        </div>
      ) : error && tasks.length === 0 ? (
        <ErrorState
          title="Unable to load recent tasks"
          description={error}
          onRetry={onRetry}
          retrying={loading}
          className="py-10"
        />
      ) : tasks.length === 0 ? (
        <EmptyState
          icon={<ListTodo size={25} />}
          title="No tasks yet"
          description="You haven't created any tasks yet. Create your first task to get started."
          action={
            <Button
              size="sm"
              onClick={onViewAll}
              leftIcon={<Plus size={16} aria-hidden="true" />}
            >
              Create your first task
            </Button>
          }
        />
      ) : (
        <>
          <div className="hidden overflow-x-auto md:block">
            <table className="w-full min-w-[650px] text-left text-sm">
              <thead className="bg-slate-50 text-xs uppercase text-slate-500 dark:bg-slate-900/60 dark:text-slate-400">
                <tr>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Task
                  </th>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Priority
                  </th>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Status
                  </th>
                  <th scope="col" className="px-6 py-4 font-semibold">
                    Task ID
                  </th>
                </tr>
              </thead>

              <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                {tasks.map((task) => (
                  <tr
                    key={task.id}
                    className="transition-colors hover:bg-slate-50 dark:hover:bg-slate-800/60"
                  >
                    <td className="px-6 py-4 font-medium text-slate-800 dark:text-slate-200">
                      <span className="break-words">{task.title}</span>
                    </td>

                    <td className="px-6 py-4">
                      <Badge variant={task.priority} className="capitalize">
                        {task.priority}
                      </Badge>
                    </td>

                    <td className="px-6 py-4">
                      <Badge
                        variant={task.completed ? "completed" : "pending"}
                      >
                        {task.completed ? "Completed" : "Pending"}
                      </Badge>
                    </td>

                    <td className="px-6 py-4 text-slate-500 dark:text-slate-400">
                      #{task.id}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <ul className="divide-y divide-slate-100 md:hidden dark:divide-slate-800">
            {tasks.map((task) => (
              <li key={task.id} className="p-4">
                <p className="break-words font-medium text-slate-800 dark:text-slate-200">
                  {task.title}
                </p>

                <div className="mt-2 flex flex-wrap gap-2">
                  <Badge variant={task.priority} className="capitalize">
                    {task.priority}
                  </Badge>

                  <Badge variant={task.completed ? "completed" : "pending"}>
                    {task.completed ? "Completed" : "Pending"}
                  </Badge>
                </div>

                <p className="mt-2 text-xs text-slate-500 dark:text-slate-400">
                  Task #{task.id}
                </p>
              </li>
            ))}
          </ul>
        </>
      )}
    </Card>
  );
}
