import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ProjectInfo } from "../../types/addons";
import { ProjectsCard } from "./ProjectsCard";

const project = (name: string, framework_name: string | null = null): ProjectInfo => ({
  name,
  path: `C:/CHAMP/projects/${name}`,
  framework: framework_name?.toLowerCase() ?? null,
  framework_name,
  web_root: "",
  php_requirement: null,
  has_composer: false,
  has_vendor: false,
  has_env: false,
  has_env_example: false,
  url: `http://${name}.localhost/`,
});

const renderCard = (projects: ProjectInfo[], webServerRunning = true) => {
  const props = {
    projects,
    loaded: true,
    webServerRunning,
    openExternal: vi.fn(),
    openFolder: vi.fn(),
    openTerminal: vi.fn(),
    onNewProject: vi.fn(),
    onConfigure: vi.fn(),
  };
  render(<ProjectsCard {...props} />);
  return props;
};

describe("ProjectsCard", () => {
  it("reaches every project action in one click", () => {
    const props = renderCard([project("shop", "Laravel")]);
    const row = screen.getByTestId("project-shop");
    const buttons = row.querySelectorAll(".project-actions button");
    fireEvent.click(buttons[0]);
    expect(props.openExternal).toHaveBeenCalledWith("http://shop.localhost/");
    fireEvent.click(buttons[1]);
    expect(props.openFolder).toHaveBeenCalledWith("C:/CHAMP/projects/shop");
    fireEvent.click(buttons[2]);
    expect(props.openTerminal).toHaveBeenCalledWith("C:/CHAMP/projects/shop");
    fireEvent.click(screen.getByTestId("project-config-shop"));
    expect(props.onConfigure).toHaveBeenCalledWith("shop");
    fireEvent.click(screen.getByTestId("projects-new"));
    expect(props.onNewProject).toHaveBeenCalled();
  });

  it("does not open a site while the web server is stopped", () => {
    renderCard([project("shop")], false);
    const row = screen.getByTestId("project-shop");
    expect(row.querySelector(".project-name")).toBeDisabled();
    expect(row.querySelector(".project-actions button")).toBeDisabled();
  });

  it("shows a hint when there are no projects", () => {
    renderCard([]);
    expect(screen.getByTestId("projects-new")).toBeInTheDocument();
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
  });

  it("filters a long list by name or framework", () => {
    const names = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"];
    renderCard([...names.map((name) => project(name)), project("blog", "WordPress")]);
    const filter = screen.getByRole("textbox");
    fireEvent.change(filter, { target: { value: "word" } });
    expect(screen.getByTestId("project-blog")).toBeInTheDocument();
    expect(screen.queryByTestId("project-alpha")).not.toBeInTheDocument();
  });
});
