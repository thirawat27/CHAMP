import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { BackupsOverview, isValidComposerPackage, isValidProjectName } from "../../types/addons";
import { BackupsPanel } from "./BackupsPanel";
import { QuickAppPanel } from "./QuickAppPanel";
import { WorkersPanel } from "./WorkersPanel";

const OVERVIEW: BackupsOverview = {
  folder: "C:/CHAMP/backups",
  engine: "mysql",
  running: true,
  databases: ["blog", "shop"],
  last_auto_ms: null,
  settings: { auto: false, interval_hours: 24, keep: 7 },
  entries: [
    {
      file: "mysql_shop_20261202-091500.sql",
      path: "C:/CHAMP/backups/mysql_shop_20261202-091500.sql",
      engine: "mysql",
      database: "shop",
      size: 2048,
      modified_ms: 1_780_000_000_000,
      auto: false,
    },
    {
      file: "postgresql_old_20261201-091500.sql",
      path: "C:/CHAMP/backups/auto/postgresql_old_20261201-091500.sql",
      engine: "postgresql",
      database: "old",
      size: 10,
      modified_ms: 1_779_000_000_000,
      auto: true,
    },
  ],
};

describe("project name and package rules", () => {
  it("accepts only .localhost labels the backend accepts", () => {
    for (const good of ["shop", "my-shop", "a1"]) expect(isValidProjectName(good)).toBe(true);
    for (const bad of ["", "Shop", "1shop", "shop-", "my_shop", "adminer", "a".repeat(64)]) {
      expect(isValidProjectName(bad)).toBe(false);
    }
  });

  it("accepts only Composer vendor/package names", () => {
    expect(isValidComposerPackage("laravel/laravel")).toBe(true);
    expect(isValidComposerPackage("my.vendor/my-app_2")).toBe(true);
    for (const bad of ["laravel", "a/b/c", "Vendor/pkg", "vendor/pkg --dev", "vendor/-x"]) {
      expect(isValidComposerPackage(bad)).toBe(false);
    }
  });
});

describe("QuickAppPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      switch (command) {
        case "get_project_info":
          return [{ name: "taken" }];
        case "get_quick_app_templates":
          return [
            { id: "blank", name: "Blank", package: null, needs_composer: false },
            { id: "laravel", name: "Laravel", package: "laravel/laravel", needs_composer: true },
            { id: "composer", name: "Composer package", package: null, needs_composer: true },
          ];
        case "create_quick_app":
          return {
            project: "my-shop",
            path: "C:/CHAMP/projects/my-shop",
            url: "http://my-shop.localhost/",
            database: "my_shop",
            notes: ["Run php artisan migrate."],
          };
        default:
          return null;
      }
    });
  });

  it("creates a project with its database and offers to open it", async () => {
    const openExternal = vi.fn();
    render(<QuickAppPanel openExternal={openExternal} openFolder={vi.fn()} />);
    const create = screen.getByTestId("quick-app-create");
    expect(create).toBeDisabled();

    fireEvent.change(screen.getByTestId("quick-app-name"), { target: { value: "My-Shop" } });
    expect(create).toBeEnabled();
    fireEvent.click(create);

    await waitFor(() => expect(screen.getByTestId("quick-app-result")).toBeInTheDocument());
    expect(invoke).toHaveBeenCalledWith("create_quick_app", {
      request: { name: "my-shop", template: "laravel", package: null, create_database: true },
    });
    expect(screen.getByText("Run php artisan migrate.")).toBeInTheDocument();
    fireEvent.click(screen.getByText(/Open site|เปิดเว็บ/));
    expect(openExternal).toHaveBeenCalledWith("http://my-shop.localhost/");
  });

  it("offers to start the stack only while it is stopped", () => {
    const onStartStack = vi.fn();
    const props = { openExternal: vi.fn(), openFolder: vi.fn(), onStartStack };
    const { rerender } = render(<QuickAppPanel {...props} stackRunning={false} />);
    fireEvent.click(screen.getByTestId("quick-app-start").querySelector("button")!);
    expect(onStartStack).toHaveBeenCalledOnce();
    rerender(<QuickAppPanel {...props} stackRunning />);
    expect(screen.queryByTestId("quick-app-start")).not.toBeInTheDocument();
  });

  it("refuses a folder that exists and a bad Composer package", async () => {
    render(<QuickAppPanel openExternal={vi.fn()} openFolder={vi.fn()} />);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_project_info", expect.anything()));
    fireEvent.change(screen.getByTestId("quick-app-name"), { target: { value: "taken" } });
    await waitFor(() => expect(screen.getByTestId("quick-app-create")).toBeDisabled());

    fireEvent.change(screen.getByTestId("quick-app-name"), { target: { value: "fresh" } });
    await waitFor(() =>
      expect(screen.getByRole("option", { name: "Composer package" })).toBeTruthy()
    );
    fireEvent.change(screen.getByTestId("quick-app-template"), { target: { value: "composer" } });
    expect(screen.getByTestId("quick-app-create")).toBeDisabled();
  });
});

describe("WorkersPanel", () => {
  it("never saves a new task over an existing one", async () => {
    const worker = {
      id: "queue",
      project: "blog",
      name: "Blog queue",
      args: ["artisan", "queue:work"],
      enabled: true,
      state: "stopped",
      command_line: "php artisan queue:work",
      error: null,
    };
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "get_workers" || command === "save_worker") return [worker];
      return command === "get_project_info" ? [{ name: "shop", framework: "laravel" }] : null;
    });
    render(<WorkersPanel />);
    await screen.findByTestId("worker-queue");
    fireEvent.click(screen.getByRole("button", { name: /Add|เพิ่ม/ }));
    const form = await screen.findByTestId("worker-form");
    const [id] = Array.from(form.querySelectorAll("input"));
    expect(id).toHaveValue("queue-2");

    fireEvent.change(form.querySelector("select")!, { target: { value: "shop" } });
    const save = form.querySelector('button[type="submit"]')!;
    expect(save).toBeEnabled();
    fireEvent.change(id, { target: { value: "queue" } });
    expect(save).toBeDisabled();
  });
});

describe("BackupsPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      switch (command) {
        case "get_backups":
          return OVERVIEW;
        case "restore_backup":
          return { database: "shop", safety_backup: null };
        case "set_backup_settings":
          return { auto: true, interval_hours: 24, keep: 7 };
        default:
          return null;
      }
    });
  });

  it("restores only after the inline confirmation", async () => {
    render(<BackupsPanel openFolder={vi.fn()} />);
    const row = await screen.findByTestId("backup-mysql_shop_20261202-091500.sql");
    fireEvent.click(row.querySelector("button") as HTMLButtonElement);
    expect(invoke).not.toHaveBeenCalledWith("restore_backup", expect.anything());

    fireEvent.click(screen.getByTestId("backup-confirm"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("restore_backup", {
        file: "mysql_shop_20261202-091500.sql",
        auto: false,
        database: "shop",
      })
    );
  });

  it("says when the last automatic backup failed", async () => {
    vi.mocked(invoke).mockResolvedValue({
      ...OVERVIEW,
      settings: { ...OVERVIEW.settings, auto: true },
      last_auto_error: "Backing up `shop` failed: disk full",
    });
    render(<BackupsPanel openFolder={vi.fn()} />);
    expect(await screen.findByTestId("backup-auto-error")).toHaveTextContent("disk full");
  });

  it("disables restore for a dump of the other engine", async () => {
    render(<BackupsPanel openFolder={vi.fn()} />);
    const row = await screen.findByTestId("backup-auto/postgresql_old_20261201-091500.sql");
    expect(row.querySelector("button")).toBeDisabled();
  });

  it("backs up the chosen database and saves the schedule", async () => {
    render(<BackupsPanel openFolder={vi.fn()} />);
    fireEvent.change(await screen.findByTestId("backup-database"), {
      target: { value: "blog" },
    });
    fireEvent.click(screen.getByTestId("backup-now"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("backup_database", { database: "blog" })
    );
    fireEvent.click(await screen.findByTestId("backup-auto"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_backup_settings", {
        settings: { auto: true, interval_hours: 24, keep: 7 },
      })
    );
  });
});
