/**
 * App update state shared by the dashboard banner and the Settings panel.
 *
 * Updates come from GitHub Releases through the Tauri updater plugin, which
 * only installs packages signed with CHAMP's release key.
 */

import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, Update } from "@tauri-apps/plugin-updater";
import { create } from "zustand";
import { AUTO_CHECK_INTERVAL_MS } from "../constants";
import { AppPaths } from "../types/services";
import { isTauriRuntime } from "../utils/tauri";

type UpdatePhase =
  "idle" | "checking" | "available" | "current" | "unpublished" | "installing" | "error";

const LAST_CHECK_KEY = "champ:last-update-check";
const RELEASES_URL = "https://github.com/thirawat27/CHAMP/releases";

interface UpdateState {
  phase: UpdatePhase;
  update: Update | null;
  /** Download percent while installing, when the size is known. */
  progress: number | null;
  error: string | null;
  checkedAt: number | null;
  /**
   * Started from the portable zip. The signed update is an installer, which
   * would add a second CHAMP instead of replacing this one, so the release
   * page is opened instead.
   */
  portablePackage: boolean;
  checkNow: (options?: { silent?: boolean }) => Promise<void>;
  /** Check once a day at most; failures stay silent. */
  autoCheck: () => Promise<void>;
  install: () => Promise<void>;
  dismiss: () => void;
}

const readLastCheck = (): number | null => {
  try {
    const value = Number(localStorage.getItem(LAST_CHECK_KEY));
    return Number.isFinite(value) && value > 0 ? value : null;
  } catch {
    return null;
  }
};

/** The updater's error when the newest GitHub release has no `latest.json`. */
const isNoUpdateManifest = (error: unknown) => /valid release JSON/i.test(String(error));

export const useUpdateStore = create<UpdateState>((set, get) => ({
  phase: "idle",
  update: null,
  progress: null,
  error: null,
  checkedAt: readLastCheck(),
  portablePackage: false,

  checkNow: async ({ silent = false } = {}) => {
    if (!isTauriRuntime() || get().phase === "checking" || get().phase === "installing") return;
    set({ phase: "checking", error: null });
    try {
      const [update, paths] = await Promise.all([
        check(),
        invoke<AppPaths>("get_app_paths").catch(() => null),
      ]);
      set({ portablePackage: paths?.portable_package === true });
      const now = Date.now();
      try {
        localStorage.setItem(LAST_CHECK_KEY, String(now));
      } catch {
        // Storage can be unavailable; the next start simply checks again.
      }
      set({ update, phase: update ? "available" : "current", checkedAt: now });
    } catch (error) {
      if (isNoUpdateManifest(error)) {
        set({ phase: "unpublished", checkedAt: Date.now() });
        return;
      }
      set(silent ? { phase: "idle" } : { phase: "error", error: String(error) });
    }
  },

  autoCheck: async () => {
    const last = get().checkedAt;
    if (last && Date.now() - last < AUTO_CHECK_INTERVAL_MS) return;
    await get().checkNow({ silent: true });
  },

  install: async () => {
    const update = get().update;
    if (!update) return;
    if (get().portablePackage) {
      try {
        await openUrl(`${RELEASES_URL}/tag/v${update.version}`);
      } catch (error) {
        set({ phase: "error", error: String(error) });
      }
      return;
    }
    set({ phase: "installing", progress: null, error: null });
    let prepared = false;
    try {
      let total = 0;
      let downloaded = 0;
      await update.download((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          if (total > 0) set({ progress: Math.min(100, Math.round((downloaded / total) * 100)) });
        }
      });
      // The installer replaces the app, so stop every service first. Only now:
      // a failed download must leave the running stack alone.
      await invoke("prepare_for_update");
      prepared = true;
      await update.install();
      await relaunch();
    } catch (error) {
      set({ phase: "error", error: String(error), progress: null });
      // The app was not replaced: bring back what prepare_for_update stopped.
      if (prepared) {
        await invoke("resume_after_failed_update").catch((resumeError) =>
          console.warn("Could not restart services after a failed update:", resumeError)
        );
      }
    }
  },

  dismiss: () => set({ phase: "idle" }),
}));
