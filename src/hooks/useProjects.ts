import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { ProjectInfo } from "../types/addons";

export interface ProjectList {
  projects: ProjectInfo[];
  loaded: boolean;
  refresh: () => Promise<void>;
}

/** The project folders (`get_project_info`); empty on failure. `refresh` rescans. */
export function useProjectList(): ProjectList {
  const [projects, setProjects] = useState<ProjectInfo[]>([]);
  const [loaded, setLoaded] = useState(false);

  const refresh = useCallback(async () => {
    try {
      const list = await invoke<ProjectInfo[]>("get_project_info", { name: null });
      setProjects(Array.isArray(list) ? list : []);
    } catch {
      setProjects([]);
    } finally {
      setLoaded(true);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return { projects, loaded, refresh };
}

/** The project folders, loaded once; empty on failure. */
export function useProjects(): ProjectInfo[] {
  return useProjectList().projects;
}
