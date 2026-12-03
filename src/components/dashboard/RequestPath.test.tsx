import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ServiceState, ServiceType } from "../../types/services";
import { RequestPath } from "./RequestPath";

const renderPath = () =>
  render(
    <>
      <RequestPath
        services={{
          [ServiceType.MySQL]: {
            service_type: ServiceType.MySQL,
            state: ServiceState.Error,
            port: 3306,
          },
        }}
        stackServiceTypes={[ServiceType.Caddy, ServiceType.PhpFpm, ServiceType.MySQL]}
        caddyPort={8080}
        isCaddyRunning={false}
        allRunning={false}
        runningCount={0}
        totalCount={3}
        databaseToolName="phpMyAdmin"
        onOpenWebsite={vi.fn()}
        onOpenDatabaseTool={vi.fn()}
      />
      <article id={`service-card-${ServiceType.MySQL}`} tabIndex={-1} data-testid="card" />
    </>
  );

describe("RequestPath", () => {
  it("jumps to a service card when its node is clicked", () => {
    renderPath();
    const card = screen.getByTestId("card");
    const scrollIntoView = vi.fn();
    card.scrollIntoView = scrollIntoView;

    fireEvent.click(screen.getByTestId(`path-node-${ServiceType.MySQL}`));

    expect(scrollIntoView).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(card);
    expect(card.classList.contains("revealed")).toBe(true);
  });

  it("names each service node for screen readers", () => {
    renderPath();
    expect(screen.getByTestId(`path-node-${ServiceType.MySQL}`).getAttribute("aria-label")).toMatch(
      /MySQL/
    );
  });
});
