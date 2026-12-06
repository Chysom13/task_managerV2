import { Check, ListFilter, ListTodo, Pencil, Search, Trash2 } from "lucide-react";

import type { Task } from "../../types/task";
import { Badge, Button, EmptyState, ErrorState, Spinner } from "../ui";

export interface TaskTableProps {
  tasks: Task[];
  loading: boolean;
  retrying: boolean;
  error: string;
  updatingTaskIds: ReadonlySet<number>;
  searchTerm: string;
  hasActiveFilters: boolean;
  onToggleCompleted: (task: Task) => void;
  onEdit: (task: Task) => void;
  onDelete: (task: Task) => void;
  onCreate: () => void;
  onClearSearch: () => void;
  onResetFilters: () => void;
  onRetry: () => void;
}

const SKELETON_ROWS = 5;

function CompletionToggle({
  task,
  updating,
  onToggle,
}: {
  task: Task;
  updating: boolean;
  onToggle: (task: Task) => void;
}) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={task.completed}
      aria-label={`Mark ${task.title} ${
        task.completed ? "pending" : "completed"
      }`}
      aria-busy={updating || undefined}
      disabled={updating}
      onClick={() => onToggle(task)}
      className={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded border transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 focus-visible:ring-offset-2 focus-visible:ring-offset-white disabled:cursor-not-allowed disabled:opacity-50 dark:focus-visible:ring-blue-400 dark:focus-visible:ring-offset-slate-900 ${
        task.completed
          ? "border-green-600 bg-green-600 text-white dark:border-green-500 dark:bg-green-500"
          : "border-slate-300 hover:border-blue-500 dark:border-slate-600 dark:hover:border-blue-400"
      }`}
    >
      {updating ? (
        <Spinner size="sm" label={null} />
      ) : (
        task.completed && <Check size={13} aria-hidden="true" />
      )}
    </button>
  );
}

function TaskTitle({ task }: { task: Task }) {
  return (
    <span
      className={
        task.completed
          ? "break-words text-slate-400 line-through dark:text-slate-500"
          : "break-words font-medium text-slate-800 dark:text-slate-200"
      }
    >
      {task.title}
    </span>
  );
}

export default function TaskTable({
  tasks,
  loading,
  retrying,
  error,
  updatingTaskIds,
  searchTerm,
  hasActiveFilters,
  onToggleCompleted,
  onEdit,
  onDelete,
  onCreate,
  onClearSearch,
  onResetFilters,
  onRetry,
}: TaskTableProps) {
  const showSkeletons = loading && tasks.length === 0;

  if (showSkeletons) {
    return (
      <div role="status" aria-busy="true" aria-label="Loading tasks">
        <div className="hidden overflow-x-auto md:block">
          <table className="w-full min-w-[640px] text-left text-sm">
            <thead className="bg-slate-50 text-xs uppercase text-slate-500 dark:bg-slate-900/60 dark:text-slate-400">
              <tr>
                <th scope="col" className="px-6 py-4">
                  Task
                </th>
                <th scope="col" className="px-6 py-4">
                  Priority
                </th>
                <th scope="col" className="px-6 py-4">
                  Status
                </th>
                <th scope="col" className="px-6 py-4 text-right">
                  Actions
                </th>
              </tr>
            </thead>

            <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
              {Array.from({ length: SKELETON_ROWS }).map((_, index) => (
                <tr key={`skeleton-${index}`} className="animate-pulse">
                  <td className="px-6 py-4">
                    <div className="flex items-center gap-3">
                      <div className="h-5 w-5 rounded border border-slate-200 bg-slate-100 dark:border-slate-700 dark:bg-slate-800" />
                      <div className="h-4 w-40 max-w-full rounded bg-slate-200 dark:bg-slate-700" />
                    </div>
                  </td>
                  <td className="px-6 py-4">
                    <div className="h-6 w-16 rounded-full bg-slate-200 dark:bg-slate-700" />
                  </td>
                  <td className="px-6 py-4">
                    <div className="h-6 w-20 rounded-full bg-slate-200 dark:bg-slate-700" />
                  </td>
                  <td className="px-6 py-4">
                    <div className="flex justify-end gap-2">
                      <div className="h-8 w-8 rounded-lg bg-slate-200 dark:bg-slate-700" />
                      <div className="h-8 w-8 rounded-lg bg-slate-200 dark:bg-slate-700" />
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <ul className="divide-y divide-slate-100 md:hidden dark:divide-slate-800">
          {Array.from({ length: SKELETON_ROWS }).map((_, index) => (
            <li key={`mobile-skeleton-${index}`} className="animate-pulse p-4">
              <div className="flex items-start gap-3">
                <div className="mt-0.5 h-5 w-5 rounded border border-slate-200 bg-slate-100 dark:border-slate-700 dark:bg-slate-800" />
                <div className="min-w-0 flex-1">
                  <div className="h-4 w-3/4 rounded bg-slate-200 dark:bg-slate-700" />
                  <div className="mt-3 flex gap-2">
                    <div className="h-6 w-16 rounded-full bg-slate-200 dark:bg-slate-700" />
                    <div className="h-6 w-20 rounded-full bg-slate-200 dark:bg-slate-700" />
                  </div>
                </div>
              </div>
              <div className="mt-3 flex justify-end gap-2">
                <div className="h-8 w-16 rounded-lg bg-slate-200 dark:bg-slate-700" />
                <div className="h-8 w-16 rounded-lg bg-slate-200 dark:bg-slate-700" />
              </div>
            </li>
          ))}
        </ul>
      </div>
    );
  }

  if (tasks.length === 0) {
    if (error) {
      return (
        <ErrorState
          title="Unable to load tasks"
          description={error}
          onRetry={onRetry}
          retrying={retrying}
          className="py-10"
        />
      );
    }

    if (searchTerm) {
      return (
        <EmptyState
          icon={<Search size={25} />}
          title="No matching tasks"
          description={
            <>
              No tasks match{" "}
              <span className="font-medium text-slate-700 dark:text-slate-200">
                "{searchTerm}"
              </span>
              . Try a different search term.
            </>
          }
          action={
            <>
              <Button
                variant="secondary"
                size="sm"
                onClick={onClearSearch}
                leftIcon={<Search size={16} aria-hidden="true" />}
              >
                Clear search
              </Button>

              {hasActiveFilters && (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={onResetFilters}
                  leftIcon={<ListFilter size={16} aria-hidden="true" />}
                >
                  Reset all filters
                </Button>
              )}
            </>
          }
        />
      );
    }

    if (hasActiveFilters) {
      return (
        <EmptyState
          icon={<ListFilter size={25} />}
          title="No tasks match these filters"
          description="No tasks match the selected status or priority filter. Adjust or reset them to see more tasks."
          action={
            <Button
              variant="secondary"
              size="sm"
              onClick={onResetFilters}
              leftIcon={<ListFilter size={16} aria-hidden="true" />}
            >
              Reset filters
            </Button>
          }
        />
      );
    }

    return (
      <EmptyState
        icon={<ListTodo size={25} />}
        title="No tasks yet"
        description="You haven't created any tasks yet. Create your first task to get started."
        action={
          <Button
            size="sm"
            onClick={onCreate}
            leftIcon={<ListTodo size={16} aria-hidden="true" />}
          >
            Create your first task
          </Button>
        }
      />
    );
  }

  return (
    <>
      <div className="hidden overflow-x-auto md:block">
        <table className="w-full min-w-[640px] text-left text-sm">
          <thead className="bg-slate-50 text-xs uppercase text-slate-500 dark:bg-slate-900/60 dark:text-slate-400">
            <tr>
              <th scope="col" className="px-6 py-4">
                Task
              </th>
              <th scope="col" className="px-6 py-4">
                Priority
              </th>
              <th scope="col" className="px-6 py-4">
                Status
              </th>
              <th scope="col" className="px-6 py-4 text-right">
                Actions
              </th>
            </tr>
          </thead>

          <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
            {tasks.map((task) => (
              <tr key={task.id} className="hover:bg-slate-50 dark:hover:bg-slate-800/60">
                <td className="px-6 py-4">
                  <div className="flex items-start gap-3">
                    <CompletionToggle
                      task={task}
                      updating={updatingTaskIds.has(task.id)}
                      onToggle={onToggleCompleted}
                    />
                    <TaskTitle task={task} />
                  </div>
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

                <td className="px-6 py-4">
                  <div className="flex justify-end gap-2">
                    <Button
                      variant="icon"
                      size="sm"
                      aria-label={`Edit ${task.title}`}
                      title="Edit task"
                      onClick={() => onEdit(task)}
                    >
                      <Pencil size={17} aria-hidden="true" />
                    </Button>

                    <Button
                      variant="icon"
                      size="sm"
                      aria-label={`Delete ${task.title}`}
                      title="Delete task"
                      onClick={() => onDelete(task)}
                    >
                      <Trash2
                        size={17}
                        aria-hidden="true"
                        className="text-red-600 dark:text-red-400"
                      />
                    </Button>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <ul className="divide-y divide-slate-100 md:hidden dark:divide-slate-800">
        {tasks.map((task) => (
          <li key={task.id} className="p-4">
            <div className="flex items-start gap-3">
              <CompletionToggle
                task={task}
                updating={updatingTaskIds.has(task.id)}
                onToggle={onToggleCompleted}
              />

              <div className="min-w-0 flex-1">
                <TaskTitle task={task} />

                <div className="mt-2 flex flex-wrap gap-2">
                  <Badge variant={task.priority} className="capitalize">
                    {task.priority}
                  </Badge>

                  <Badge
                    variant={task.completed ? "completed" : "pending"}
                  >
                    {task.completed ? "Completed" : "Pending"}
                  </Badge>
                </div>
              </div>
            </div>

            <div className="mt-3 flex justify-end gap-2">
              <Button
                variant="ghost"
                size="sm"
                aria-label={`Edit ${task.title}`}
                onClick={() => onEdit(task)}
                leftIcon={<Pencil size={15} aria-hidden="true" />}
              >
                Edit
              </Button>

              <Button
                variant="ghost"
                size="sm"
                aria-label={`Delete ${task.title}`}
                onClick={() => onDelete(task)}
                leftIcon={
                  <Trash2
                    size={15}
                    aria-hidden="true"
                    className="text-red-600 dark:text-red-400"
                  />
                }
              >
                Delete
              </Button>
            </div>
          </li>
        ))}
      </ul>
    </>
  );
}
