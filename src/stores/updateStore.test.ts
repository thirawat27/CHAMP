import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, Update } from "@tauri-apps/plugin-updater";
import { useUpdateStore } from "./updateStore";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn() }));
vi.mock("../utils/tauri", () => ({ isTauriRuntime: () => true }));

const makeUpdate = (download: () => Promise<void>) =>
  ({
    version: "9.9.9",
    download: vi.fn(download),
    install: vi.fn(async () => {}),
  }) as unknown as Update;

describe("update install", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUpdateStore.setState({
      phase: "available",
      update: null,
      progress: null,
      error: null,
      portablePackage: false,
    });
  });

  it("opens the release page instead of running the installer in a portable copy", async () => {
    const update = makeUpdate(async () => {});
    useUpdateStore.setState({ update, portablePackage: true });

    await useUpdateStore.getState().install();

    expect(openUrl).toHaveBeenCalledWith("https://github.com/thirawat27/CHAMP/releases/tag/v9.9.9");
    expect(update.download).not.toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalledWith("prepare_for_update");
    expect(relaunch).not.toHaveBeenCalled();
  });

  it("leaves services running when the download fails", async () => {
    const update = makeUpdate(() => Promise.reject(new Error("offline")));
    useUpdateStore.setState({ update });

    await useUpdateStore.getState().install();

    expect(invoke).not.toHaveBeenCalledWith("prepare_for_update");
    expect(update.install).not.toHaveBeenCalled();
    expect(relaunch).not.toHaveBeenCalled();
    expect(useUpdateStore.getState().phase).toBe("error");
    expect(useUpdateStore.getState().error).toContain("offline");
  });

  it("stops services only after the download, then installs and relaunches", async () => {
    const order: string[] = [];
    const update = makeUpdate(async () => {
      order.push("download");
    });
    vi.mocked(update.install).mockImplementation(async () => {
      order.push("install");
    });
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      order.push(command);
    });
    vi.mocked(relaunch).mockImplementation(async () => {
      order.push("relaunch");
    });
    useUpdateStore.setState({ update });

    await useUpdateStore.getState().install();

    expect(order).toEqual(["download", "prepare_for_update", "install", "relaunch"]);
  });

  it("restarts what it stopped when the install itself fails", async () => {
    const order: string[] = [];
    const update = makeUpdate(async () => {});
    vi.mocked(update.install).mockRejectedValue(new Error("installer failed"));
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      order.push(command);
    });
    useUpdateStore.setState({ update });

    await useUpdateStore.getState().install();

    expect(order).toEqual(["prepare_for_update", "resume_after_failed_update"]);
    expect(relaunch).not.toHaveBeenCalled();
    expect(useUpdateStore.getState().phase).toBe("error");
  });
});

describe("update check", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUpdateStore.setState({ phase: "idle", update: null, error: null });
  });

  it("reports a release without an update manifest as a normal state, not a failure", async () => {
    vi.mocked(check).mockRejectedValue(
      new Error("Could not fetch a valid release JSON from the remote")
    );

    await useUpdateStore.getState().checkNow();

    expect(useUpdateStore.getState().phase).toBe("unpublished");
    expect(useUpdateStore.getState().error).toBeNull();
  });

  it("still reports other check failures", async () => {
    vi.mocked(check).mockRejectedValue(new Error("network down"));

    await useUpdateStore.getState().checkNow();

    expect(useUpdateStore.getState().phase).toBe("error");
    expect(useUpdateStore.getState().error).toContain("network down");
  });

  it("remembers that CHAMP runs from the portable zip", async () => {
    vi.mocked(check).mockResolvedValue(null);
    vi.mocked(invoke).mockResolvedValue({ portable_package: true });

    await useUpdateStore.getState().checkNow();

    expect(invoke).toHaveBeenCalledWith("get_app_paths");
    expect(useUpdateStore.getState().portablePackage).toBe(true);
  });
});
