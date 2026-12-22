/**
 * Dashboard Component Tests
 * Phase 3: Process Manager UI
 */

import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Dashboard } from "./Dashboard";
import { ServiceType, ServiceState } from "../types/services";

// Mock Tauri API
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

describe("Dashboard Component", () => {
  const mockServiceMap = {
    [ServiceType.Caddy]: {
      service_type: ServiceType.Caddy,
      state: ServiceState.Stopped,
      port: 8080,
      error_message: null,
    },
    [ServiceType.PhpFpm]: {
      service_type: ServiceType.PhpFpm,
      state: ServiceState.Stopped,
      port: 9000,
      error_message: null,
    },
    [ServiceType.MySQL]: {
      service_type: ServiceType.MySQL,
      state: ServiceState.Stopped,
      port: 3306,
      error_message: null,
    },
    [ServiceType.PostgreSQL]: {
      service_type: ServiceType.PostgreSQL,
      state: ServiceState.Stopped,
      port: 5432,
      error_message: null,
    },
  };
  const mockAppPaths = {
    base_dir: "C:\\CHAMP",
    portable: true,
    runtime_dir: "C:\\CHAMP\\runtime",
    config_dir: "C:\\CHAMP\\config",
    mysql_data_dir: "C:\\CHAMP\\mysql\\data",
    postgresql_data_dir: "C:\\CHAMP\\postgresql\\data",
    logs_dir: "C:\\CHAMP\\logs",
    projects_dir: "C:\\CHAMP\\projects",
  };
  const mockSystemMetrics = {
    cpu_usage: 12.5,
    memory_used_bytes: 4 * 1024 * 1024 * 1024,
    memory_total_bytes: 16 * 1024 * 1024 * 1024,
    network_rx_bps: 128_000,
    network_tx_bps: 64_000,
  };

  beforeEach(() => {
    vi.clearAllMocks();
    // Don't use fake timers - they cause issues with async/await in tests
  });

  afterEach(() => {
    vi.clearAllTimers();
  });

  describe("TC-PM-DASH-01: Initial Display", () => {
    it("should render all service cards", async () => {
      vi.mocked(invoke).mockResolvedValue(mockServiceMap);

      render(<Dashboard />);

      // Wait for initial fetch
      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("get_all_statuses");
      });

      // Check service cards are rendered
      expect(screen.getByTestId("service-card-caddy")).toBeInTheDocument();
      expect(screen.getByTestId("service-card-php-fpm")).toBeInTheDocument();
      expect(screen.getByTestId("service-card-mysql")).toBeInTheDocument();
      // MySQL and PostgreSQL fill one database role, so only one card shows.
      expect(screen.queryByTestId("service-card-postgresql")).not.toBeInTheDocument();
    });

    const mockDatabaseSettings = (phpmyadmin: string, database_engine?: string) => {
      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        switch (cmd) {
          case "get_all_statuses":
            return mockServiceMap;
          case "get_app_paths":
            return mockAppPaths;
          case "get_installed_versions":
            return { mysql: "9.7.4", phpmyadmin: "5.2.3" };
          case "get_settings":
            return {
              web_port: 8080,
              php_port: 9000,
              mysql_port: 3306,
              postgresql_port: 5432,
              auto_start_services: false,
              auto_check_updates: false,
              package_selection: {
                php: "php-8.5",
                mysql: "mysql-9.7",
                postgresql: "postgresql-18",
                phpmyadmin,
                database_engine,
              },
            };
          case "get_system_metrics":
            return mockSystemMetrics;
          default:
            return {};
        }
      });
    };

    it("switches the database engine from the database card", async () => {
      mockDatabaseSettings("phpmyadmin-5.2");

      render(<Dashboard />);

      const postgres = await screen.findByTestId("engine-option-postgresql");
      expect(screen.getByTestId("engine-option-mysql")).toBeDisabled();

      fireEvent.click(postgres);

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("switch_database_engine", { engine: "postgresql" });
      });
    });

    it("shows PostgreSQL as the database card when it is the selected engine", async () => {
      mockDatabaseSettings("adminer-6.2");

      render(<Dashboard />);

      expect(await screen.findByTestId("service-card-postgresql")).toBeInTheDocument();
      expect(screen.queryByTestId("service-card-mysql")).not.toBeInTheDocument();
    });

    it("keeps MySQL as the engine when Adminer is the manager", async () => {
      mockDatabaseSettings("adminer-6.2", "mysql");

      render(<Dashboard />);

      expect(await screen.findByTestId("service-card-mysql")).toBeInTheDocument();
      expect(screen.queryByTestId("service-card-postgresql")).not.toBeInTheDocument();
      expect(screen.getByTestId("tool-option-adminer")).toBeDisabled();
      expect(screen.getByTestId("tool-option-phpmyadmin")).toBeEnabled();
    });

    it("switches the database manager from the database card", async () => {
      mockDatabaseSettings("phpmyadmin-5.2", "mysql");

      render(<Dashboard />);

      fireEvent.click(await screen.findByTestId("tool-option-adminer"));

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("switch_database_tool", { tool: "adminer" });
      });
    });

    it("offers only Adminer when PostgreSQL is the engine", async () => {
      mockDatabaseSettings("adminer-6.2", "postgresql");

      render(<Dashboard />);

      expect(await screen.findByTestId("tool-option-adminer")).toBeInTheDocument();
      expect(screen.queryByTestId("tool-option-phpmyadmin")).not.toBeInTheDocument();
    });

    it("should fetch service statuses on mount", async () => {
      vi.mocked(invoke).mockResolvedValue(mockServiceMap);

      render(<Dashboard />);

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("get_all_statuses");
      });
    });

    it("should display status bar", async () => {
      vi.mocked(invoke).mockResolvedValue(mockServiceMap);

      render(<Dashboard />);

      await waitFor(() => {
        const statusBar = screen.getByTestId("status-bar");
        expect(statusBar).toBeInTheDocument();
      });
    });
  });

  describe("TC-PM-DASH-02: Status Refresh", () => {
    it("should call get_all_statuses multiple times", async () => {
      vi.mocked(invoke).mockResolvedValue(mockServiceMap);

      render(<Dashboard />);

      // Wait for initial fetch
      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("get_all_statuses");
      });

      // Wait a bit and check that it was called again (due to interval)
      await waitFor(
        () => {
          expect(vi.mocked(invoke).mock.calls.length).toBeGreaterThan(1);
        },
        { timeout: 3000 }
      );
    });
  });

  describe("TC-PM-DASH-03: Start Service", () => {
    it("should call start_service when Start button is clicked", async () => {
      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        switch (cmd) {
          case "get_all_statuses":
            return mockServiceMap;
          case "start_service":
            return mockServiceMap;
          case "get_app_paths":
            return mockAppPaths;
          case "get_installed_versions":
            return {};
          case "get_system_metrics":
            return mockSystemMetrics;
          default:
            return {};
        }
      });

      render(<Dashboard />);

      await waitFor(() => {
        const startButton = screen.getByTestId("start-button-caddy");
        fireEvent.click(startButton);
      });

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("start_service", { service: ServiceType.Caddy });
      });
    });
  });

  describe("TC-PM-DASH-04: Stop Service", () => {
    it("should call stop_service when Stop button is clicked", async () => {
      const runningMap = {
        ...mockServiceMap,
        [ServiceType.Caddy]: {
          ...mockServiceMap[ServiceType.Caddy],
          state: ServiceState.Running,
        },
      };

      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        switch (cmd) {
          case "get_all_statuses":
            return runningMap;
          case "stop_service":
            return runningMap;
          case "get_app_paths":
            return mockAppPaths;
          case "get_installed_versions":
            return {};
          case "get_system_metrics":
            return mockSystemMetrics;
          default:
            return {};
        }
      });

      render(<Dashboard />);

      await waitFor(() => {
        const stopButton = screen.getByTestId("stop-button-caddy");
        fireEvent.click(stopButton);
      });

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("stop_service", { service: ServiceType.Caddy });
      });
    });
  });

  describe("TC-PM-DASH-05: Restart Service", () => {
    it("should call restart_service when Restart button is clicked", async () => {
      const runningMap = {
        ...mockServiceMap,
        [ServiceType.Caddy]: {
          ...mockServiceMap[ServiceType.Caddy],
          state: ServiceState.Running,
        },
      };

      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        switch (cmd) {
          case "get_all_statuses":
            return runningMap;
          case "restart_service":
            return runningMap;
          case "get_app_paths":
            return mockAppPaths;
          case "get_installed_versions":
            return {};
          case "get_system_metrics":
            return mockSystemMetrics;
          default:
            return {};
        }
      });

      render(<Dashboard />);

      await waitFor(() => {
        const restartButton = screen.getByTestId("restart-button-caddy");
        fireEvent.click(restartButton);
      });

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("restart_service", { service: ServiceType.Caddy });
      });
    });
  });

  describe("TC-PM-DASH-06: Error Handling", () => {
    it("should display error when service fails to start", async () => {
      const errorMessage = "Port 8080 already in use";
      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        if (cmd === "get_all_statuses") {
          return {
            ...mockServiceMap,
            [ServiceType.Caddy]: {
              ...mockServiceMap[ServiceType.Caddy],
              state: ServiceState.Error,
              error_message: errorMessage,
            },
          };
        }
        return { success: false, error: errorMessage };
      });

      render(<Dashboard />);

      await waitFor(() => {
        expect(screen.getByText(errorMessage)).toBeInTheDocument();
      });
    });

    it("should show error state badge when service fails", async () => {
      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        if (cmd === "get_all_statuses") {
          return {
            ...mockServiceMap,
            [ServiceType.PhpFpm]: {
              ...mockServiceMap[ServiceType.PhpFpm],
              state: ServiceState.Error,
              error_message: "Failed to start",
            },
          };
        }
        return {};
      });

      render(<Dashboard />);

      await waitFor(() => {
        const badge = screen.getByTestId("service-state-php-fpm");
        expect(badge).toHaveTextContent("Error");
      });
    });
  });

  describe("TC-PM-DASH-07: Quick Actions", () => {
    it("should display app name without version", async () => {
      vi.mocked(invoke).mockResolvedValue(mockServiceMap);

      render(<Dashboard />);

      await waitFor(() => {
        expect(screen.getByText("CHAMP By Thirawat27")).toBeInTheDocument();
      });
    });
  });

  describe("Log Doctor", () => {
    const failedMap = {
      ...mockServiceMap,
      [ServiceType.MySQL]: {
        ...mockServiceMap[ServiceType.MySQL],
        state: ServiceState.Error,
        error_message: "Can't start server: Bind on TCP/IP port: Address already in use",
      },
    };
    const diagnosis = {
      service: ServiceType.MySQL,
      ai_used: false,
      matches: [
        {
          id: "port-in-use",
          title: { en: "Port is already in use", th: "พอร์ตถูกโปรแกรมอื่นใช้อยู่" },
          cause: { en: "Another program uses the port.", th: "มีโปรแกรมอื่นใช้พอร์ต" },
          steps: { en: ["Pick a free port in `Settings`."], th: ["เปลี่ยนพอร์ตใน `Settings`"] },
          confidence: 0.93,
          evidence: "Bind on TCP/IP port: Address already in use",
          method: "signature",
          action: "open_settings",
          url: null,
        },
      ],
      excerpt: ["Bind on TCP/IP port: Address already in use"],
      log_files: ["C:\\CHAMP\\logs\\mysql.log"],
    };

    const mockDoctor = async (cmd: string) => {
      switch (cmd) {
        case "get_all_statuses":
          return failedMap;
        case "get_app_paths":
          return mockAppPaths;
        case "get_installed_versions":
          return {};
        case "get_settings":
          return {};
        case "get_system_metrics":
          return mockSystemMetrics;
        case "get_log_doctor_status":
          return {
            installed: false,
            downloading: false,
            model_name: "potion-base-8M",
            parameters: "7.6M",
            download_bytes: 30920426,
          };
        case "diagnose_service":
          return diagnosis;
        default:
          return {};
      }
    };

    it("should diagnose a failed service from its card", async () => {
      vi.mocked(invoke).mockImplementation(mockDoctor);

      render(<Dashboard />);

      fireEvent.click(await screen.findByTestId(`diagnose-button-${ServiceType.MySQL}`));

      expect(await screen.findByText("Port is already in use")).toBeInTheDocument();
      expect(invoke).toHaveBeenCalledWith("diagnose_service", { service: ServiceType.MySQL });
      expect(screen.getByRole("button", { name: /enable ai \(29 mb\)/i })).toBeInTheDocument();
    });

    it("should open settings from the suggested fix", async () => {
      vi.mocked(invoke).mockImplementation(mockDoctor);

      render(<Dashboard />);

      fireEvent.click(await screen.findByTestId(`diagnose-button-${ServiceType.MySQL}`));
      fireEvent.click(await screen.findByRole("button", { name: /open settings/i }));

      await waitFor(() => {
        expect(screen.queryByTestId("log-doctor")).not.toBeInTheDocument();
        expect(screen.getByRole("dialog", { name: /settings/i })).toBeInTheDocument();
      });
    });
  });

  describe("HTTPS tunnel preview", () => {
    it("should show the generated public HTTPS URL", async () => {
      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        switch (cmd) {
          case "get_all_statuses":
            return mockServiceMap;
          case "get_app_paths":
            return mockAppPaths;
          case "get_installed_versions":
            return {};
          case "get_settings":
            return {};
          case "get_system_metrics":
            return mockSystemMetrics;
          case "get_https_tunnel_status":
            return {
              running: true,
              url: "https://demo.ngrok-free.app",
              ready: true,
              local_url: "http://127.0.0.1:8080",
              error: null,
              log_path: "C:\\CHAMP\\logs\\https-tunnel.log",
              pid: 1234,
              authtoken_configured: true,
            };
          default:
            return {};
        }
      });

      render(<Dashboard />);

      expect(await screen.findByTestId("https-tunnel-panel")).toBeInTheDocument();
      expect(await screen.findByText("https://demo.ngrok-free.app")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /^copy$/i })).toBeInTheDocument();
    });

    it("should ask for an ngrok authtoken and save it", async () => {
      let authtokenConfigured = false;
      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        const tunnelStatus = {
          running: false,
          url: null,
          ready: false,
          local_url: "",
          error: null,
          log_path: null,
          pid: null,
          authtoken_configured: authtokenConfigured,
        };
        switch (cmd) {
          case "get_all_statuses":
            return mockServiceMap;
          case "get_app_paths":
            return mockAppPaths;
          case "get_system_metrics":
            return mockSystemMetrics;
          case "get_https_tunnel_status":
            return tunnelStatus;
          case "set_ngrok_authtoken":
            authtokenConfigured = true;
            return { ...tunnelStatus, authtoken_configured: true };
          default:
            return {};
        }
      });

      render(<Dashboard />);

      const input = await screen.findByLabelText("ngrok authtoken");
      fireEvent.change(input, { target: { value: "2abcTOKEN_x" } });
      fireEvent.click(screen.getByRole("button", { name: /^save$/i }));

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("set_ngrok_authtoken", { token: "2abcTOKEN_x" });
        expect(screen.queryByLabelText("ngrok authtoken")).not.toBeInTheDocument();
      });
      expect(screen.getByRole("button", { name: /change authtoken/i })).toBeInTheDocument();
    });

    it("saves a reserved ngrok domain and shows it on the card", async () => {
      let configuredDomain = "";
      vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
        const tunnelStatus = {
          running: false,
          url: null,
          ready: false,
          local_url: "",
          error: null,
          log_path: null,
          pid: null,
          authtoken_configured: true,
          configured_domain: configuredDomain,
        };
        switch (cmd) {
          case "get_all_statuses":
            return mockServiceMap;
          case "get_app_paths":
            return mockAppPaths;
          case "get_system_metrics":
            return mockSystemMetrics;
          case "get_https_tunnel_status":
            return tunnelStatus;
          case "set_ngrok_domain":
            configuredDomain = (args as { domain?: string } | undefined)?.domain ?? "";
            return { ...tunnelStatus, configured_domain: configuredDomain };
          default:
            return {};
        }
      });

      render(<Dashboard />);

      // The form stays collapsed until asked for, so the card keeps its height.
      expect(screen.queryByLabelText(/static domain/i)).not.toBeInTheDocument();
      fireEvent.click(await screen.findByRole("button", { name: /set static domain/i }));
      const input = await screen.findByLabelText(/static domain/i);
      fireEvent.change(input, { target: { value: "top-deadly-squirrel.ngrok-free.app" } });
      fireEvent.click(screen.getByRole("button", { name: /save domain/i }));

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith("set_ngrok_domain", {
          domain: "top-deadly-squirrel.ngrok-free.app",
        });
        expect(screen.queryByLabelText(/static domain/i)).not.toBeInTheDocument();
      });
      expect(screen.getByTitle("top-deadly-squirrel.ngrok-free.app")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /change domain/i })).toBeInTheDocument();
    });
  });

  describe("TC-PM-DASH-08: All Services Running", () => {
    it("should show all services as running when all started", async () => {
      const allRunningMap = {
        [ServiceType.Caddy]: {
          ...mockServiceMap[ServiceType.Caddy],
          state: ServiceState.Running,
        },
        [ServiceType.PhpFpm]: {
          ...mockServiceMap[ServiceType.PhpFpm],
          state: ServiceState.Running,
        },
        [ServiceType.MySQL]: {
          ...mockServiceMap[ServiceType.MySQL],
          state: ServiceState.Running,
        },
        [ServiceType.PostgreSQL]: {
          ...mockServiceMap[ServiceType.PostgreSQL],
          state: ServiceState.Running,
        },
      };

      vi.mocked(invoke).mockResolvedValue(allRunningMap);

      render(<Dashboard />);

      await waitFor(() => {
        expect(screen.getByTestId("service-state-caddy")).toHaveTextContent("Running");
        expect(screen.getByTestId("service-state-php-fpm")).toHaveTextContent("Running");
        expect(screen.getByTestId("service-state-mysql")).toHaveTextContent("Running");
      });
    });
  });

  describe("Stack command feedback", () => {
    it("should show immediate feedback when Start Stack is clicked", async () => {
      const allRunningMap = {
        [ServiceType.Caddy]: {
          ...mockServiceMap[ServiceType.Caddy],
          state: ServiceState.Running,
        },
        [ServiceType.PhpFpm]: {
          ...mockServiceMap[ServiceType.PhpFpm],
          state: ServiceState.Running,
        },
        [ServiceType.MySQL]: {
          ...mockServiceMap[ServiceType.MySQL],
          state: ServiceState.Running,
        },
        [ServiceType.PostgreSQL]: {
          ...mockServiceMap[ServiceType.PostgreSQL],
          state: ServiceState.Running,
        },
      };
      let resolveStart: (value: typeof allRunningMap) => void = () => {};

      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        switch (cmd) {
          case "get_all_statuses":
            return mockServiceMap;
          case "start_all_services":
            return new Promise((resolve) => {
              resolveStart = resolve;
            });
          case "get_app_paths":
            return mockAppPaths;
          case "get_installed_versions":
            return {};
          case "get_settings":
            return {};
          case "get_system_metrics":
            return mockSystemMetrics;
          default:
            return {};
        }
      });

      render(<Dashboard />);

      const startButton = await screen.findByTitle("Start All Services (Ctrl+S)");
      fireEvent.click(startButton);

      expect(await screen.findByText("Starting stack")).toBeInTheDocument();
      expect(screen.getAllByRole("button", { name: /starting/i })[0]).toBeDisabled();

      resolveStart(allRunningMap);

      await waitFor(() => {
        expect(screen.getByText("Stack started")).toBeInTheDocument();
      });
    });

    it("should show immediate feedback when Restart is clicked", async () => {
      const runningMap = {
        [ServiceType.Caddy]: {
          ...mockServiceMap[ServiceType.Caddy],
          state: ServiceState.Running,
        },
        [ServiceType.PhpFpm]: {
          ...mockServiceMap[ServiceType.PhpFpm],
          state: ServiceState.Running,
        },
        [ServiceType.MySQL]: {
          ...mockServiceMap[ServiceType.MySQL],
          state: ServiceState.Running,
        },
        [ServiceType.PostgreSQL]: {
          ...mockServiceMap[ServiceType.PostgreSQL],
          state: ServiceState.Running,
        },
      };
      let resolveRestart: (value: typeof runningMap) => void = () => {};

      vi.mocked(invoke).mockImplementation(async (cmd: string) => {
        switch (cmd) {
          case "get_all_statuses":
            return runningMap;
          case "restart_all_services":
            return new Promise((resolve) => {
              resolveRestart = resolve;
            });
          case "get_app_paths":
            return mockAppPaths;
          case "get_installed_versions":
            return {};
          case "get_settings":
            return {};
          case "get_system_metrics":
            return mockSystemMetrics;
          default:
            return {};
        }
      });

      render(<Dashboard />);

      await screen.findByRole("button", { name: /restart/i });
      const restartButton = screen.getAllByRole("button", { name: /restart/i })[0];
      fireEvent.click(restartButton);

      expect(await screen.findByText("Restarting stack")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /restarting/i })).toBeDisabled();
      // Restart keeps a running database up; only Caddy and PHP restart.
      expect(screen.getByTestId(`service-state-${ServiceType.MySQL}`)).toHaveTextContent(
        /running/i
      );
      expect(screen.getByTestId(`service-state-${ServiceType.Caddy}`)).toHaveTextContent(
        /starting/i
      );

      resolveRestart(runningMap);

      await waitFor(() => {
        expect(screen.getByText("Stack restarted")).toBeInTheDocument();
      });
    });
  });
});

describe("Dashboard keyboard and command safety", () => {
  const stopped = (service_type: ServiceType, port: number) => ({
    service_type,
    state: ServiceState.Stopped,
    port,
  });
  const running = (service_type: ServiceType, port: number) => ({
    service_type,
    state: ServiceState.Running,
    port,
  });
  const runningMap = {
    [ServiceType.Caddy]: running(ServiceType.Caddy, 8080),
    [ServiceType.PhpFpm]: running(ServiceType.PhpFpm, 9000),
    [ServiceType.MySQL]: running(ServiceType.MySQL, 3306),
    [ServiceType.PostgreSQL]: stopped(ServiceType.PostgreSQL, 5432),
  };
  const stoppedMap = {
    [ServiceType.Caddy]: stopped(ServiceType.Caddy, 8080),
    [ServiceType.PhpFpm]: stopped(ServiceType.PhpFpm, 9000),
    [ServiceType.MySQL]: stopped(ServiceType.MySQL, 3306),
    [ServiceType.PostgreSQL]: stopped(ServiceType.PostgreSQL, 5432),
  };

  const mockBackend = (statuses: unknown, overrides: Record<string, unknown> = {}) => {
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd in overrides) return overrides[cmd];
      if (cmd === "get_all_statuses") return statuses;
      if (cmd === "get_https_tunnel_status") {
        return {
          running: false,
          url: null,
          ready: false,
          local_url: "",
          error: null,
          log_path: null,
          pid: null,
          authtoken_configured: false,
        };
      }
      return {};
    });
  };

  const invoked = (command: string) =>
    vi.mocked(invoke).mock.calls.some(([name]) => name === command);

  const caddyRunning = () =>
    waitFor(() => expect(screen.getByTestId("service-state-caddy")).toHaveTextContent("Running"));

  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("keeps Ctrl+X as Cut while typing instead of stopping the stack", async () => {
    mockBackend(runningMap);
    render(<Dashboard />);
    await caddyRunning();

    const input = await screen.findByLabelText("ngrok authtoken");
    const notPrevented = fireEvent.keyDown(input, { code: "KeyX", ctrlKey: true });

    expect(notPrevented).toBe(true);
    expect(invoked("stop_all_services")).toBe(false);
  });

  it("stops the stack with Ctrl+X outside a text field", async () => {
    mockBackend(runningMap, { stop_all_services: stoppedMap });
    render(<Dashboard />);
    await caddyRunning();
    // Ctrl+X works exactly when the Stop button does. Startup work (status,
    // tunnel, PHP update checks) can keep it locked for a moment on slow CI.
    await waitFor(() => expect(screen.getByTitle(/^Stop All Services/)).toBeEnabled());

    fireEvent.keyDown(document.body, { code: "KeyX", ctrlKey: true });

    await waitFor(() => expect(invoked("stop_all_services")).toBe(true));
  });

  it("ignores stack shortcuts while a modal is open, but still claims the key", async () => {
    mockBackend(stoppedMap);
    render(<Dashboard />);
    await screen.findByTestId("start-button-caddy");

    fireEvent.keyDown(document.body, { key: "F1", code: "F1" });
    await screen.findByTestId("guide");
    const notPrevented = fireEvent.keyDown(document.body, { code: "KeyS", ctrlKey: true });

    expect(notPrevented).toBe(false);
    expect(invoked("start_all_services")).toBe(false);
  });

  it("does not treat Ctrl+Shift+D as the database shortcut", async () => {
    mockBackend(runningMap);
    render(<Dashboard />);
    await caddyRunning();

    const notPrevented = fireEvent.keyDown(document.body, {
      code: "KeyD",
      ctrlKey: true,
      shiftKey: true,
    });

    expect(notPrevented).toBe(true);
  });

  it("closes only the top dialog on Esc", async () => {
    mockBackend(stoppedMap);
    render(<Dashboard />);
    await screen.findByTestId("start-button-caddy");

    fireEvent.keyDown(document.body, { code: "Comma", ctrlKey: true });
    await screen.findByRole("dialog", { name: /settings/i });
    fireEvent.keyDown(document.body, { key: "F1", code: "F1" });
    await screen.findByTestId("guide");

    fireEvent.keyDown(window, { code: "Escape" });

    await waitFor(() => expect(screen.queryByTestId("guide")).not.toBeInTheDocument());
    expect(screen.getByRole("dialog", { name: /settings/i })).toBeInTheDocument();
  });

  it("does not open Settings behind another window", async () => {
    mockBackend(stoppedMap);
    render(<Dashboard />);
    await screen.findByTestId("start-button-caddy");
    fireEvent.keyDown(document.body, { key: "F1", code: "F1" });
    await screen.findByTestId("guide");
    fireEvent.keyDown(document.body, { code: "Comma", ctrlKey: true });
    expect(screen.queryByRole("dialog", { name: /settings/i })).not.toBeInTheDocument();
  });

  it("runs one service command at a time", async () => {
    let finish: (value: unknown) => void = () => {};
    mockBackend(stoppedMap, {
      start_service: new Promise((resolve) => {
        finish = resolve;
      }),
    });
    render(<Dashboard />);

    fireEvent.click(await screen.findByTestId("start-button-caddy"));
    await waitFor(() => expect(invoked("start_service")).toBe(true));

    // Every other card is locked while the first command runs.
    expect(screen.getByTestId("start-button-php-fpm")).toBeDisabled();
    expect(screen.getByTestId("start-button-mysql")).toBeDisabled();
    expect(screen.getByTestId("start-button-php-fpm")).not.toHaveTextContent(/starting/i);
    fireEvent.click(screen.getByTestId("start-button-php-fpm"));

    const startCalls = vi.mocked(invoke).mock.calls.filter(([name]) => name === "start_service");
    expect(startCalls).toEqual([["start_service", { service: ServiceType.Caddy }]]);

    finish(stoppedMap);
    await waitFor(() => expect(screen.getByTestId("start-button-php-fpm")).toBeEnabled());
  });

  it("does not let an older poll overwrite the state of a running command", async () => {
    let finishPoll: (value: unknown) => void = () => {};
    let polls = 0;
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === "get_all_statuses") {
        polls += 1;
        if (polls === 2) {
          return new Promise((resolve) => {
            finishPoll = resolve;
          });
        }
        return stoppedMap;
      }
      if (cmd === "start_service") return new Promise(() => {});
      return {};
    });
    render(<Dashboard />);
    await screen.findByTestId("start-button-caddy");
    await waitFor(() => expect(polls).toBeGreaterThanOrEqual(2), { timeout: 5000 });

    fireEvent.click(screen.getByTestId("start-button-caddy"));
    await waitFor(() =>
      expect(screen.getByTestId("service-state-caddy")).toHaveTextContent("Starting")
    );

    finishPoll(stoppedMap);
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(screen.getByTestId("service-state-caddy")).toHaveTextContent("Starting");
  }, 10000);
});
