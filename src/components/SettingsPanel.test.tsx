import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsPanel } from "./SettingsPanel";

const settings = {
  web_port: 8080,
  php_port: 9000,
  mysql_port: 3306,
  postgresql_port: 5432,
  auto_start_services: false,
  package_selection: { php: "php-8.4", mysql: "mysql-8.4", phpmyadmin: "phpmyadmin-5.2" },
};

describe("SettingsPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      switch (command) {
        case "get_settings":
          return settings;
        case "get_available_packages_cmd":
        case "refresh_runtime_catalog":
          return { php: [], mysql: [], postgresql: [], phpmyadmin: [] };
        case "get_installed_php_versions":
          return [];
        case "get_runtime_platform":
          return "windowsX64";
        default:
          return null;
      }
    });
  });

  it("shows one category at a time and remembers the last one", async () => {
    const { unmount } = render(<SettingsPanel onClose={vi.fn()} />);
    const general = await screen.findByTestId("settings-nav-general");
    expect(general).toHaveAttribute("aria-selected", "true");

    fireEvent.click(screen.getByTestId("settings-nav-ports"));
    expect(screen.getByTestId("settings-nav-ports")).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByTestId("settings-nav-addons")).not.toBeInTheDocument();
    unmount();

    render(<SettingsPanel onClose={vi.fn()} />);
    expect(await screen.findByTestId("settings-nav-ports")).toHaveAttribute(
      "aria-selected",
      "true"
    );
  });

  it("turns project domains off and saves it with the other settings", async () => {
    render(<SettingsPanel onClose={vi.fn()} initialSection="general" />);
    const section = await screen.findByTestId("project-domains-section");
    expect(section).toHaveTextContent("http://<folder>.localhost");
    const toggle = section.querySelector("input") as HTMLInputElement;
    expect(toggle.checked).toBe(true);

    fireEvent.click(toggle);
    expect(section).toHaveTextContent("only at http://localhost:8080/<folder>/");
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        "save_settings",
        expect.objectContaining({
          settings: expect.objectContaining({ project_domains: false }),
        })
      )
    );
  });

  it("opens on the requested category", async () => {
    window.localStorage.setItem("champ.settings.section", "ai");
    render(<SettingsPanel onClose={vi.fn()} initialSection="ports" />);
    expect(await screen.findByTestId("settings-nav-ports")).toHaveAttribute(
      "aria-selected",
      "true"
    );
  });

  it("switches a PHP extension at once and shows the new state", async () => {
    const extensions = (gmp: boolean) => ({
      php: "php-8.5",
      ext_dir: "C:\\champ\\php\\ext",
      extensions: [
        {
          name: "gd",
          file: "C:\\champ\\php\\ext\\php_gd.dll",
          enabled: true,
          default_enabled: true,
        },
        {
          name: "gmp",
          file: "C:\\champ\\php\\ext\\php_gmp.dll",
          enabled: gmp,
          default_enabled: false,
        },
      ],
      php_ini: "C:\\champ\\config\\php.ini",
      user_ini: "C:\\champ\\config\\php-user.ini",
      cli_ini: null,
    });
    const base = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "get_php_extensions") return extensions(false);
      if (command === "set_php_extension") return extensions(true);
      return base(command, args as never);
    });

    render(<SettingsPanel onClose={vi.fn()} initialSection="php-extensions" />);
    const section = await screen.findByTestId("php-extensions");
    expect(await screen.findByText("gmp")).toBeInTheDocument();
    expect(section).toHaveTextContent("php-user.ini");
    const gmp = screen.getByText("gmp").closest("label")!.querySelector("input")!;
    expect(gmp.checked).toBe(false);

    fireEvent.click(gmp);
    expect(invoke).toHaveBeenCalledWith("set_php_extension", { name: "gmp", enabled: true });
    await vi.waitFor(() => expect(gmp.checked).toBe(true));
  });

  const saved = () =>
    vi.mocked(invoke).mock.calls.find(([command]) => command === "save_settings")?.[1] as {
      settings: typeof settings;
    };
  const answer = (replies: Record<string, () => unknown>) => {
    const base = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) =>
      command in replies ? replies[command]() : base(command, args as never)
    );
  };

  it("keeps changes made elsewhere while the panel was open", async () => {
    let stored: object = settings;
    answer({ get_settings: () => stored });
    render(<SettingsPanel onClose={vi.fn()} initialSection="ports" />);
    const web = await screen.findByDisplayValue("8080");

    // The dashboard or an agent switches the engine and turns auto start on.
    stored = {
      ...settings,
      auto_start_services: true,
      package_selection: { ...settings.package_selection, database_engine: "postgresql" },
    };
    fireEvent.change(web, { target: { value: "8090" } });
    fireEvent.blur(web);
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    await vi.waitFor(() => expect(saved()).toBeDefined());
    expect(saved().settings).toMatchObject({
      web_port: 8090,
      auto_start_services: true,
      package_selection: { database_engine: "postgresql" },
    });
  });

  it("does not keep part of a port that was erased", async () => {
    render(<SettingsPanel onClose={vi.fn()} initialSection="ports" />);
    const web = await screen.findByDisplayValue("8080");
    for (const value of ["808", "80", "8", ""]) fireEvent.change(web, { target: { value } });
    fireEvent.blur(web);
    expect(web).toHaveValue(8080);
  });

  it("says the settings were saved when only the restart failed", async () => {
    answer({ save_settings: () => "port 8080 is busy" });
    const onClose = vi.fn();
    const onSettingsChanged = vi.fn();
    render(<SettingsPanel onClose={onClose} onSettingsChanged={onSettingsChanged} />);
    await screen.findByTestId("project-domains-section");
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText(/Settings were saved, but.*port 8080 is busy/)).toBeVisible();
    expect(onSettingsChanged).toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });
});
