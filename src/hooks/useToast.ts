import { useCallback, useEffect, useState } from "react";
import { TOAST_DISMISS_MS } from "../constants";
import { DashboardNotice } from "../types/dashboard";

interface ToastController {
  notice: DashboardNotice | null;
  notify: (notice: DashboardNotice) => void;
  dismiss: () => void;
}

/**
 * Owns the single toast notice state shared across the dashboard.
 *
 * Only one notice is visible at a time. Success notices auto-dismiss. `info`
 * (pending) and `error` notices persist until replaced or dismissed: an error
 * can carry log lines that take longer than a few seconds to read.
 */
export function useToast(): ToastController {
  const [notice, setNotice] = useState<DashboardNotice | null>(null);

  const notify = useCallback((next: DashboardNotice) => {
    setNotice(next);
  }, []);

  const dismiss = useCallback(() => {
    setNotice(null);
  }, []);

  useEffect(() => {
    if (!notice || notice.tone !== "success") return undefined;

    const timeout = window.setTimeout(() => {
      setNotice(null);
    }, TOAST_DISMISS_MS);

    return () => window.clearTimeout(timeout);
  }, [notice]);

  return { notice, notify, dismiss };
}
