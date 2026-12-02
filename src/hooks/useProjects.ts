import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { ProjectInfo } from "../types/addons";

/** The project folders (`get_project_info`), loaded once; empty on failure. */
export function useProjects(): ProjectInfo[] {
  const [projects, setProjects] = useState<ProjectInfo[]>([]);

  useEffect(() => {
    let cancelled = false;
    Promise.resolve()
      .then(() => invoke<ProjectInfo[]>("get_project_info", { name: null }))
      .then((list) => {
        if (!cancelled) setProjects(Array.isArray(list) ? list : []);
      })
      .catch(() => {
        if (!cancelled) setProjects([]);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return projects;
}
