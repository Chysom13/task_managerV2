import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import {
  AlertCircle,
  ChevronLeft,
  ChevronRight,
  Plus,
  RefreshCw,
  X,
} from "lucide-react";

import type { Task, TaskStats } from "../types/task";
import taskService from "../services/taskService";
import type {
  TaskListResponse,
  TaskQueryParams,
} from "../services/taskService";
import {
  Button,
  Card,
  ConfirmDialog,
  PageHeader,
  Spinner,
} from "../components/ui";
import {
  TaskFilters,
  TaskFormModal,
  TaskSummary,
  TaskTable,
} from "../components/tasks";
import type {
  PriorityFilter,
  SortOrder,
  StatusFilter,
  TaskFormValues,
} from "../components/tasks";
import { getErrorMessage, isCanceledRequest } from "../utils/errors";
import { useDebouncedValue } from "../utils/useDebouncedValue";

const PAGE_SIZE = 5;
const SEARCH_DEBOUNCE_MS = 350;

export default function Tasks() {
  // List data
  const [tasks, setTasks] = useState<Task[]>([]);
  const [pagination, setPagination] =
    useState<TaskListResponse["pagination"] | null>(null);
  const [listLoading, setListLoading] = useState(true);
  const [listError, setListError] = useState("");
  const [refreshToken, setRefreshToken] = useState(0);

  // Filters
  const [searchInput, setSearchInput] = useState("");
  const debouncedSearch = useDebouncedValue(searchInput, SEARCH_DEBOUNCE_MS);
  const trimmedSearch = debouncedSearch.trim();
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [priorityFilter, setPriorityFilter] = useState<PriorityFilter>("all");
  const [sortOrder, setSortOrder] = useState<SortOrder>("newest");
  const [currentPage, setCurrentPage] = useState(1);

  // User-wide statistics
  const [stats, setStats] = useState<TaskStats | null>(null);
  const [statsLoading, setStatsLoading] = useState(true);
  const [statsToken, setStatsToken] = useState(0);

  // Create / edit
  const [isFormOpen, setIsFormOpen] = useState(false);
  const [editingTask, setEditingTask] = useState<Task | null>(null);
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState("");
  const savingRef = useRef(false);

  // Delete
  const [taskToDelete, setTaskToDelete] = useState<Task | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState("");
  const deletingRef = useRef(false);

  // Completion toggles
  const [updatingTaskIds, setUpdatingTaskIds] = useState<Set<number>>(new Set());
  // Synchronous lock: state updates are async, so rapid clicks could
  // otherwise slip past the guard before React re-renders.
  const updatingTaskIdsRef = useRef<Set<number>>(new Set());

  const isSearchPending = searchInput !== debouncedSearch;

  // Debounced list fetching with cancellation and stale-response protection.
  // While the user is still typing `searchInput` differs from the debounced
  // value, so no request is issued until typing settles.
  useEffect(() => {
    if (isSearchPending) return;

    const controller = new AbortController();
    let active = true;

    async function load() {
      setListLoading(true);

      const params: TaskQueryParams = {
        page: currentPage,
        limit: PAGE_SIZE,
        sort_by: sortOrder === "title" ? "title" : "id",
        sort_order: sortOrder === "oldest" || sortOrder === "title" ? "asc" : "desc",
      };
      if (trimmedSearch) params.search = trimmedSearch;
      if (statusFilter !== "all") params.completed = statusFilter === "completed";
      if (priorityFilter !== "all") params.priority = priorityFilter;

      try {
        const response = await taskService.getTasks(params, controller.signal);
        if (!active) return;
        setTasks(response.data);
        setPagination(response.pagination);
        setListError("");
      } catch (error) {
        if (!active || isCanceledRequest(error)) return;
        setListError(getErrorMessage(error, "Unable to load tasks. Please try again."));
      } finally {
        if (active) setListLoading(false);
      }
    }

    void load();
    return () => {
      active = false;
      controller.abort();
    };
  }, [
    currentPage,
    debouncedSearch,
    isSearchPending,
    priorityFilter,
    refreshToken,
    sortOrder,
    statusFilter,
    trimmedSearch,
  ]);

  // Statistics are user-wide, so they are loaded separately from the list.
  useEffect(() => {
    const controller = new AbortController();
    let active = true;

    async function loadStats() {
      setStatsLoading(true);
      try {
        const nextStats = await taskService.getTaskStats(controller.signal);
        if (active) setStats(nextStats);
      } catch (error) {
        // The summary is supplemental: keep the last values on failure.
        if (!active || isCanceledRequest(error)) return;
      } finally {
        if (active) setStatsLoading(false);
      }
    }

    void loadStats();
    return () => {
      active = false;
      controller.abort();
    };
  }, [statsToken]);

  const totalPages = Math.max(1, pagination?.total_pages ?? 1);
  const totalTasks = pagination?.total_items ?? 0;
  const activePage = Math.min(pagination?.current_page ?? currentPage, totalPages);

  const hasActiveFilters = statusFilter !== "all" || priorityFilter !== "all";
  const listBusy = listLoading || isSearchPending;
  const showSkeletons = listBusy && tasks.length === 0;

  const listDescription = showSkeletons
    ? "Loading tasks..."
    : listError && tasks.length === 0
      ? "Unable to load tasks"
      : `${totalTasks} task(s) found`;

  function refreshList() {
    setRefreshToken((token) => token + 1);
  }

  function refreshStats() {
    setStatsToken((token) => token + 1);
  }

  function retryList() {
    refreshList();
  }

  function handleSearchChange(value: string) {
    setSearchInput(value);
    setCurrentPage(1);
  }

  function clearSearch() {
    setSearchInput("");
    setCurrentPage(1);
  }

  function resetFilters() {
    setSearchInput("");
    setStatusFilter("all");
    setPriorityFilter("all");
    setSortOrder("newest");
    setCurrentPage(1);
  }

  function openCreateModal() {
    setEditingTask(null);
    setFormError("");
    setIsFormOpen(true);
  }

  function openEditModal(task: Task) {
    setEditingTask(task);
    setFormError("");
    setIsFormOpen(true);
  }

  function closeForm() {
    setIsFormOpen(false);
    setEditingTask(null);
    setFormError("");
  }

  // Create or update a task. Failures stay inside the form; they never
  // activate the list-fetch retry banner.
  async function handleSave(values: TaskFormValues) {
    if (savingRef.current) return;

    savingRef.current = true;
    setSaving(true);
    setFormError("");

    const target = editingTask;

    try {
      if (target) {
        await taskService.updateTask(target.id, {
          title: values.title,
          priority: values.priority,
          completed: target.completed,
        });
      } else {
        await taskService.createTask({
          title: values.title,
          priority: values.priority,
        });
      }

      toast.success(target ? "Task updated successfully" : "Task created successfully");
      setIsFormOpen(false);
      setEditingTask(null);
      refreshStats();

      if (!target && currentPage !== 1) {
        setCurrentPage(1);
      } else {
        refreshList();
      }
    } catch (error) {
      setFormError(getErrorMessage(error, "Unable to save task. Please try again."));
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  }

  // Toggle completion with optimistic updates and per-task request locking.
  async function toggleCompleted(task: Task) {
    // Reject a second request synchronously for the same task.
    if (updatingTaskIdsRef.current.has(task.id)) return;

    updatingTaskIdsRef.current.add(task.id);
    const newCompletedStatus = !task.completed;

    setUpdatingTaskIds((current) => {
      const updated = new Set(current);
      updated.add(task.id);
      return updated;
    });

    // Update the UI immediately.
    setTasks((currentTasks) =>
      currentTasks.map((currentTask) =>
        currentTask.id === task.id
          ? { ...currentTask, completed: newCompletedStatus }
          : currentTask
      )
    );

    try {
      await taskService.patchTask(task.id, { completed: newCompletedStatus });
      toast.success(
        newCompletedStatus ? "Task marked as completed" : "Task marked as pending"
      );
      refreshStats();

      // A filtered list may no longer contain this task.
      if (statusFilter !== "all") {
        refreshList();
      }
    } catch (error) {
      // Roll back only this task, preserving other task updates.
      setTasks((currentTasks) =>
        currentTasks.map((currentTask) =>
          currentTask.id === task.id
            ? { ...currentTask, completed: task.completed }
            : currentTask
        )
      );

      // Mutation failure: announce it without touching the list error state.
      toast.error(getErrorMessage(error, "Unable to update task status."));
    } finally {
      updatingTaskIdsRef.current.delete(task.id);
      setUpdatingTaskIds((current) => {
        const updated = new Set(current);
        updated.delete(task.id);
        return updated;
      });
    }
  }

  function requestDelete(task: Task) {
    setDeleteError("");
    setTaskToDelete(task);
  }

  function closeDeleteDialog() {
    if (deletingRef.current) return;
    setTaskToDelete(null);
    setDeleteError("");
  }

  async function confirmDelete() {
    if (!taskToDelete || deletingRef.current) return;

    deletingRef.current = true;
    setDeleting(true);
    setDeleteError("");

    const target = taskToDelete;

    try {
      await taskService.deleteTask(target.id);
      toast.success("Task deleted successfully");
      setTaskToDelete(null);
      refreshStats();

      // The page just became empty: step back instead of requesting the
      // now-empty page and showing a false "no tasks" state.
      if (tasks.length === 1 && currentPage > 1) {
        setCurrentPage((page) => page - 1);
      } else {
        refreshList();
      }
    } catch (error) {
      // Delete failures stay inside the confirmation dialog.
      setDeleteError(getErrorMessage(error, "Unable to delete task."));
    } finally {
      deletingRef.current = false;
      setDeleting(false);
    }
  }

  return (
    <div className="mx-auto max-w-7xl space-y-7">
      <PageHeader
        title="My Tasks"
        description="Create, organize and track your tasks."
        actions={
          <Button
            onClick={openCreateModal}
            leftIcon={<Plus size={18} aria-hidden="true" />}
          >
            Create Task
          </Button>
        }
      />

      <TaskSummary stats={stats} loading={statsLoading} />

      {/* List-fetch errors only. Mutation errors live in their own surface. */}
      {listError && tasks.length > 0 && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-500/30 dark:bg-red-500/10 dark:text-red-300"
        >
          <div className="flex min-w-0 items-center gap-2">
            <AlertCircle size={18} aria-hidden="true" className="shrink-0" />
            <span className="break-words">{listError}</span>
          </div>

          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant="secondary"
              onClick={retryList}
              loading={listLoading}
              loadingText="Retrying..."
              leftIcon={<RefreshCw size={14} aria-hidden="true" />}
            >
              Retry
            </Button>

            <Button
              variant="icon"
              size="sm"
              aria-label="Dismiss error"
              onClick={() => setListError("")}
            >
              <X size={18} aria-hidden="true" />
            </Button>
          </div>
        </div>
      )}

      <TaskFilters
        search={searchInput}
        statusFilter={statusFilter}
        priorityFilter={priorityFilter}
        sortOrder={sortOrder}
        onSearchChange={handleSearchChange}
        onStatusFilterChange={(value) => {
          setStatusFilter(value);
          setCurrentPage(1);
        }}
        onPriorityFilterChange={(value) => {
          setPriorityFilter(value);
          setCurrentPage(1);
        }}
        onSortOrderChange={(value) => {
          setSortOrder(value);
          setCurrentPage(1);
        }}
        onReset={resetFilters}
      />

      <Card
        title="All Tasks"
        description={listDescription}
        headerAction={
          listBusy && tasks.length > 0 ? (
            <span
              role="status"
              className="flex items-center gap-2 text-xs font-medium text-slate-500 dark:text-slate-400"
            >
              <Spinner size="sm" label={null} />
              {isSearchPending ? "Searching..." : "Updating..."}
            </span>
          ) : undefined
        }
        padding="none"
        className="overflow-hidden"
      >
        <TaskTable
          tasks={tasks}
          loading={listBusy}
          retrying={listLoading}
          error={listError}
          updatingTaskIds={updatingTaskIds}
          searchTerm={trimmedSearch}
          hasActiveFilters={hasActiveFilters}
          onToggleCompleted={toggleCompleted}
          onEdit={openEditModal}
          onDelete={requestDelete}
          onCreate={openCreateModal}
          onClearSearch={clearSearch}
          onResetFilters={resetFilters}
          onRetry={retryList}
        />

        {tasks.length > 0 && (
          <div className="flex items-center justify-between border-t border-slate-200 px-5 py-4 dark:border-slate-800">
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Page {activePage} of {totalPages}
            </p>

            <div className="flex gap-2">
              <Button
                variant="icon"
                aria-label="Previous page"
                className="border border-slate-200 dark:border-slate-700"
                disabled={listBusy || activePage <= 1}
                onClick={() => setCurrentPage((page) => page - 1)}
              >
                <ChevronLeft size={18} aria-hidden="true" />
              </Button>

              <Button
                variant="icon"
                aria-label="Next page"
                className="border border-slate-200 dark:border-slate-700"
                disabled={listBusy || activePage >= totalPages}
                onClick={() => setCurrentPage((page) => page + 1)}
              >
                <ChevronRight size={18} aria-hidden="true" />
              </Button>
            </div>
          </div>
        )}
      </Card>

      {isFormOpen && (
        <TaskFormModal
          key={editingTask?.id ?? "new"}
          task={editingTask}
          submitting={saving}
          submitError={formError}
          onClose={closeForm}
          onSubmit={handleSave}
        />
      )}

      <ConfirmDialog
        open={taskToDelete !== null}
        title="Delete this task?"
        description={
          taskToDelete ? (
            <>
              Are you sure you want to delete{" "}
              <span className="font-semibold text-slate-800 dark:text-slate-100">
                "{taskToDelete.title}"
              </span>
              ? This action cannot be undone.
            </>
          ) : ""
        }
        error={deleteError}
        confirmLabel="Delete Task"
        loadingLabel="Deleting..."
        loading={deleting}
        onConfirm={() => void confirmDelete()}
        onClose={closeDeleteDialog}
      />
    </div>
  );
}
