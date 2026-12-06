import { ListFilter, RotateCcw, Search } from "lucide-react";

import type { Priority } from "../../types/task";
import { Button, Card, Input } from "../ui";

export type StatusFilter = "all" | "completed" | "pending";
export type PriorityFilter = "all" | Priority;
export type SortOrder = "newest" | "oldest" | "title";

export interface TaskFiltersProps {
  search: string;
  statusFilter: StatusFilter;
  priorityFilter: PriorityFilter;
  sortOrder: SortOrder;
  onSearchChange: (value: string) => void;
  onStatusFilterChange: (value: StatusFilter) => void;
  onPriorityFilterChange: (value: PriorityFilter) => void;
  onSortOrderChange: (value: SortOrder) => void;
  onReset: () => void;
}

const selectClasses =
  "w-full rounded-lg border border-slate-200 bg-white px-3 py-3 text-sm text-slate-900 outline-none transition focus:border-blue-500 focus-visible:ring-2 focus-visible:ring-blue-500 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100 dark:focus:border-blue-400 dark:focus-visible:ring-blue-400";

export default function TaskFilters({
  search,
  statusFilter,
  priorityFilter,
  sortOrder,
  onSearchChange,
  onStatusFilterChange,
  onPriorityFilterChange,
  onSortOrderChange,
  onReset,
}: TaskFiltersProps) {
  const hasChanges =
    search !== "" ||
    statusFilter !== "all" ||
    priorityFilter !== "all" ||
    sortOrder !== "newest";

  return (
    <Card>
      <div className="mb-4 flex items-center gap-2 text-sm font-semibold text-slate-700 dark:text-slate-200">
        <ListFilter size={18} aria-hidden="true" />
        Filter and organize
      </div>

      <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
        <Input
          type="search"
          value={search}
          onChange={(event) => onSearchChange(event.target.value)}
          placeholder="Search tasks..."
          aria-label="Search tasks"
          leadingIcon={<Search size={18} aria-hidden="true" />}
        />

        <div>
          <label htmlFor="task-status-filter" className="sr-only">
            Filter by status
          </label>

          <select
            id="task-status-filter"
            value={statusFilter}
            onChange={(event) =>
              onStatusFilterChange(event.target.value as StatusFilter)
            }
            className={selectClasses}
          >
            <option value="all">All statuses</option>
            <option value="completed">Completed</option>
            <option value="pending">Pending</option>
          </select>
        </div>

        <div>
          <label htmlFor="task-priority-filter" className="sr-only">
            Filter by priority
          </label>

          <select
            id="task-priority-filter"
            value={priorityFilter}
            onChange={(event) =>
              onPriorityFilterChange(event.target.value as PriorityFilter)
            }
            className={selectClasses}
          >
            <option value="all">All priorities</option>
            <option value="high">High priority</option>
            <option value="medium">Medium priority</option>
            <option value="low">Low priority</option>
          </select>
        </div>

        <div>
          <label htmlFor="task-sort-order" className="sr-only">
            Sort tasks
          </label>

          <select
            id="task-sort-order"
            value={sortOrder}
            onChange={(event) =>
              onSortOrderChange(event.target.value as SortOrder)
            }
            className={selectClasses}
          >
            <option value="newest">Newest first</option>
            <option value="oldest">Oldest first</option>
            <option value="title">Title A–Z</option>
          </select>
        </div>
      </div>

      <div className="mt-4 flex justify-end">
        <Button
          variant="ghost"
          size="sm"
          onClick={onReset}
          disabled={!hasChanges}
          leftIcon={<RotateCcw size={14} aria-hidden="true" />}
        >
          Reset filters
        </Button>
      </div>
    </Card>
  );
}
