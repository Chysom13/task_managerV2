
import api from "./api";

import type {
  Task,
  TaskStats,
  CreateTaskPayload,
  UpdateTaskPayload,
  PatchTaskPayload,
  Priority,
} from "../types/task";

export interface TaskQueryParams {
  limit?: number;
  page?: number;
  search?: string;
  completed?: boolean;
  priority?: Priority;
  sort_by?: "id" | "title" | "priority" | "completed";
  sort_order?: "asc" | "desc";
}

export interface TaskPagination {
  current_page: number;
  per_page: number;
  total_items: number;
  total_pages: number;
}

export interface TaskListResponse {
  data: Task[];
  pagination: TaskPagination;
}

const taskService = {
  async getTasks(
    params: TaskQueryParams = {},
    signal?: AbortSignal
  ): Promise<TaskListResponse> {
    const response = await api.get<TaskListResponse>("/tasks", {
      params,
      signal,
    });

    return response.data;
  },

  async createTask(payload: CreateTaskPayload): Promise<Task> {
    const response = await api.post<Task>("/tasks", payload);
    return response.data;
  },

  async updateTask(
    id: number,
    payload: UpdateTaskPayload
  ): Promise<Task> {
    const response = await api.put<Task>(`/tasks/${id}`, payload);
    return response.data;
  },

  async patchTask(
    id: number,
    payload: PatchTaskPayload
  ): Promise<Task> {
    const response = await api.patch<Task>(`/tasks/${id}`, payload);
    return response.data;
  },

  async getTaskStats(signal?: AbortSignal): Promise<TaskStats> {
    const response = await api.get<TaskStats>("/tasks/stats", { signal });
    return response.data;
  },

  async deleteTask(id: number): Promise<void> {
    await api.delete(`/tasks/${id}`);
  },
};

export default taskService;
