import { Menu } from "lucide-react";
import { useAuth } from "../../context/auth";

interface HeaderProps {
  onMenuClick: () => void;
  isSidebarOpen: boolean;
}

export default function Header({ onMenuClick, isSidebarOpen }: HeaderProps) {
  const { user } = useAuth();
  return (
    <header className="flex h-20 items-center justify-between border-b border-slate-200 bg-white px-5 md:px-8 dark:border-slate-800 dark:bg-slate-900">
      <div className="flex items-center gap-4">
        <button
          type="button"
          onClick={onMenuClick}
          aria-label="Open navigation menu"
          aria-expanded={isSidebarOpen}
          aria-controls="app-sidebar"
          className="rounded-lg p-1 text-slate-600 hover:text-slate-900 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 lg:hidden dark:text-slate-300 dark:hover:text-slate-100 dark:focus-visible:ring-blue-400"
        >
          <Menu size={24} aria-hidden="true" />
        </button>
      </div>

      <div className="flex items-center gap-5">
        <div
          aria-hidden="true"
          className="flex h-10 w-10 items-center justify-center rounded-full bg-blue-100 font-semibold text-blue-700 dark:bg-blue-500/20 dark:text-blue-300"
        >
          {user?.username?.charAt(0).toUpperCase() || "U"}
        </div>

        <div className="hidden min-w-0 sm:block">
          <p className="truncate text-sm font-semibold text-slate-800 dark:text-slate-100">
            {user?.username || "User"}
          </p>
          <p className="max-w-[180px] truncate text-xs text-slate-500 dark:text-slate-400">
            {user?.email || "Personal Workspace"}
          </p>
        </div>
      </div>
    </header>
  );
}
