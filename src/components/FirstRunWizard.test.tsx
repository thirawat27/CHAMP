import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getTranslation } from "../i18n/translations";
import { usePreferencesStore } from "../stores/preferencesStore";
import { FirstRunWizard } from "./FirstRunWizard";

const t = getTranslation("en");

const php = {
  id: "php-8.5",
  version: "8.5.12",
  display_name: "PHP 8.5",
  recommended: true,
  eol: false,
  lts: false,
  windowsX64: "https://example.test/a.zip",
};
const catalog = {
  php: [php],
  mysql: [{ ...php, id: "mysql-8.4", version: "8.4.7", display_name: "MySQL 8.4", lts: true }],
  postgresql: [{ ...php, id: "postgresql-18", version: "18.7", display_name: "PostgreSQL 18" }],
  phpmyadmin: [{ ...php, id: "phpmyadmin-5.2", version: "5.2.3", display_name: "phpMyAdmin 5.2" }],
};
const selection = {
  php: "php-8.5",
  mysql: "mysql-8.4",
  postgresql: "postgresql-18",
  phpmyadmin: "phpmyadmin-5.2",
};

let replies: Record<string, () => unknown>;
const calls = () => vi.mocked(invoke).mock.calls.map(([command]) => command);

describe("FirstRunWizard", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    usePreferencesStore.setState({ language: "en", t });
    replies = {
      refresh_runtime_catalog: () => catalog,
      get_available_packages_cmd: () => catalog,
      get_selected_package_ids: () => selection,
      get_installed_versions: () => ({ caddy: "2.11.9" }),
      get_runtime_platform: () => "windowsX64",
      check_existing_components: () => ({}),
      check_runtime_installed: () => false,
      check_system_dependencies: () => ({ all_satisfied: true, dependencies: [] }),
    };
    vi.mocked(invoke).mockImplementation(async (command: string) => replies[command]?.() ?? null);
  });

  const recommended = async () => {
    const button = await screen.findByRole("button", { name: t.wizardInstallRecommended });
    await waitFor(() => expect(button).toBeEnabled());
    return button;
  };

  it("installs the recommended stack from the welcome page in one click", async () => {
    render(<FirstRunWizard onComplete={vi.fn()} />);
    const button = await recommended();
    expect(screen.getByTestId("recommended-stack")).toHaveTextContent("PHP 8.5");
    fireEvent.click(button);

    await screen.findByText(t.wizardRuntimeInstalled);
    expect(invoke).toHaveBeenCalledWith("download_runtime_with_packages", {
      packageSelection: selection,
    });
  });

  it("starts the stack only when that button is chosen", async () => {
    const onComplete = vi.fn();
    render(<FirstRunWizard onComplete={onComplete} />);
    fireEvent.click(await recommended());

    fireEvent.click(await screen.findByRole("button", { name: t.wizardStartAndOpen }));
    expect(onComplete).toHaveBeenLastCalledWith(true);
    fireEvent.click(screen.getByRole("button", { name: t.wizardContinueToDashboard }));
    expect(onComplete).toHaveBeenLastCalledWith(false);
  });

  it("still asks before replacing components that are already installed", async () => {
    replies.check_existing_components = () => ({ php: "8.5.7" });
    replies.check_runtime_installed = () => true;
    render(<FirstRunWizard onComplete={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: t.wizardDownloadFresh }));
    const install = await screen.findByRole("button", { name: t.wizardDownloadAndInstall });
    await waitFor(() => expect(install).toBeEnabled());
    fireEvent.click(install);

    expect(await screen.findByRole("button", { name: t.wizardKeepAndInstall })).toBeVisible();
    expect(calls()).not.toContain("download_runtime_with_packages");
  });

  it("does not offer to use an incomplete installation", async () => {
    replies.check_existing_components = () => ({ php: "8.5.7" });
    render(<FirstRunWizard onComplete={vi.fn()} />);
    fireEvent.click(await recommended());
    expect(await screen.findByRole("button", { name: t.wizardKeepAndInstall })).toBeVisible();
    expect(screen.queryByRole("button", { name: t.wizardUseExisting })).not.toBeInTheDocument();
  });

  it("starts one install when the button is clicked twice", async () => {
    render(<FirstRunWizard onComplete={vi.fn()} />);
    const button = await recommended();
    fireEvent.click(button);
    fireEvent.click(button);
    await screen.findByText(t.wizardRuntimeInstalled);
    expect(calls().filter((name) => name === "download_runtime_with_packages")).toHaveLength(1);
  });

  it("shows a failed install and keeps what it did install on the next try", async () => {
    let installed = {};
    replies.check_existing_components = () => installed;
    replies.download_runtime_with_packages = () => {
      installed = { caddy: "2.11.9" };
      throw new Error("network down");
    };
    render(<FirstRunWizard onComplete={vi.fn()} />);
    fireEvent.click(await recommended());

    expect(await screen.findByText(/network down/)).toBeVisible();
    fireEvent.click(await screen.findByRole("button", { name: t.wizardKeepAndInstall }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("download_runtime_with_skip", {
        packageSelection: selection,
        skipList: ["caddy"],
      })
    );
  });

  it("can retry when the package list does not load", async () => {
    const down = () => {
      throw new Error("offline");
    };
    replies.refresh_runtime_catalog = down;
    replies.get_available_packages_cmd = down;
    render(<FirstRunWizard onComplete={vi.fn()} />);
    const retry = await screen.findByRole("button", { name: t.wizardRetryLoad });

    replies.refresh_runtime_catalog = () => catalog;
    fireEvent.click(retry);
    expect(await recommended()).toBeVisible();
  });
});
