import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { RefreshCw } from "lucide-react";

import taskService from "../services/taskService";
import type { Task, TaskStats } from "../types/task";
import { Button, PageHeader } from "../components/ui";
import { DashboardStats, RecentTasks } from "../components/dashboard";
import { getErrorMessage, isCanceledRequest } from "../utils/errors";

const RECENT_TASKS_LIMIT = 10;
const RECENT_TASKS_QUERY = {
  limit: RECENT_TASKS_LIMIT,
  page: 1,
  sort_by: "id",
  sort_order: "desc",
} as const;

export default function Dashboard() {
  const navigate = useNavigate();

  const [tasks, setTasks] = useState<Task[]>([]);
  const [stats, setStats] = useState<TaskStats | null>(null);

  const [tasksLoading, setTasksLoading] = useState(true);
  const [statsLoading, setStatsLoading] = useState(true);

  const [tasksError, setTasksError] = useState("");
  const [statsError, setStatsError] = useState("");

  const [statsRefreshToken, setStatsRefreshToken] = useState(0);
  const [tasksRefreshToken, setTasksRefreshToken] = useState(0);

  // Statistics come from the aggregate endpoint, never from the recent-tasks page.
  useEffect(() => {
    const controller = new AbortController();
    let active = true;

    async function loadStats() {
      setStatsLoading(true);
      setStatsError("");

      try {
        const data = await taskService.getTaskStats(controller.signal);
        if (!active) return;
        setStats(data);
      } catch (error) {
        if (!active || isCanceledRequest(error)) return;
        setStatsError(getErrorMessage(error, "Unable to load task statistics."));
      } finally {
        if (active) setStatsLoading(false);
      }
    }

    void loadStats();
    return () => {
      active = false;
      controller.abort();
    };
  }, [statsRefreshToken]);

  // Recent tasks come from the existing paginated task-list service.
  useEffect(() => {
    const controller = new AbortController();
    let active = true;

    async function loadRecentTasks() {
      setTasksLoading(true);
      setTasksError("");

      try {
        const response = await taskService.getTasks(RECENT_TASKS_QUERY, controller.signal);
        if (!active) return;
        setTasks(response.data);
      } catch (error) {
        if (!active || isCanceledRequest(error)) return;
        setTasksError(getErrorMessage(error, "Unable to load recent tasks."));
      } finally {
        if (active) setTasksLoading(false);
      }
    }

    void loadRecentTasks();
    return () => {
      active = false;
      controller.abort();
    };
  }, [tasksRefreshToken]);

  const isBusy = statsLoading || tasksLoading;

  const refreshAll = useCallback(() => {
    setStatsRefreshToken((token) => token + 1);
    setTasksRefreshToken((token) => token + 1);
  }, []);

  const retryStats = useCallback(() => {
    setStatsRefreshToken((token) => token + 1);
  }, []);

  const retryTasks = useCallback(() => {
    setTasksRefreshToken((token) => token + 1);
  }, []);

  return (
    <div className="mx-auto max-w-7xl space-y-7">
      <PageHeader
        title="Dashboard"
        description="Welcome back! Here's an overview of your tasks."
        actions={
          <>
            <Button
              variant="secondary"
              onClick={refreshAll}
              loading={isBusy}
              loadingText="Refreshing..."
              leftIcon={<RefreshCw size={16} aria-hidden="true" />}
            >
              Refresh
            </Button>

            <Button onClick={() => navigate("/tasks")}>
              View All Tasks
            </Button>
          </>
        }
      />

      <DashboardStats
        stats={stats}
        loading={statsLoading}
        error={statsError}
        onRetry={retryStats}
      />

      <RecentTasks
        tasks={tasks}
        loading={tasksLoading}
        error={tasksError}
        onRetry={retryTasks}
        onViewAll={() => navigate("/tasks")}
      />
    </div>
  );
}
