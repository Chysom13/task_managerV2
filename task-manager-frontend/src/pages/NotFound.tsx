import { Link } from "react-router-dom";
import { FileQuestion } from "lucide-react";

import { Button, Card } from "../components/ui";
import { useAuth } from "../context/auth";

export default function NotFound() {
  const { isAuthenticated } = useAuth();

  return (
    <div className="flex min-h-screen items-center justify-center bg-slate-50 px-4 py-10 dark:bg-slate-950">
      <Card className="w-full max-w-md text-center" padding="lg">
        <div
          aria-hidden="true"
          className="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400"
        >
          <FileQuestion size={28} />
        </div>

        <p className="mt-5 text-sm font-semibold text-blue-600 dark:text-blue-400">
          404
        </p>
        <h1 className="mt-2 text-2xl font-bold text-slate-900 dark:text-slate-100">
          Page not found
        </h1>
        <p className="mt-2 text-sm text-slate-500 dark:text-slate-400">
          The page you're looking for doesn't exist or may have been moved.
        </p>

        <div className="mt-6 flex justify-center">
          <Link to={isAuthenticated ? "/dashboard" : "/login"}>
            <Button>{isAuthenticated ? "Go to dashboard" : "Go to sign in"}</Button>
          </Link>
        </div>
      </Card>
    </div>
  );
}
