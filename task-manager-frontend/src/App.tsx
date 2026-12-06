import { Toaster } from "sonner";

import AppRoutes from "./routes/AppRoutes";
import { useTheme } from "./context/theme";

export default function App() {
  const { resolvedTheme } = useTheme();

  return (
    <>
      <AppRoutes />
      <Toaster
        position="top-right"
        richColors
        closeButton
        duration={3000}
        theme={resolvedTheme}
      />
    </>
  );
}