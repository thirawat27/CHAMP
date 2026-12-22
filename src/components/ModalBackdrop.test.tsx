import { fireEvent, render, screen } from "@testing-library/react";
import { ReactElement } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { AddonsController } from "../hooks/useAddons";
import { usePreferencesStore } from "../stores/preferencesStore";
import { ServiceType } from "../types/services";
import { AddonsModal } from "./AddonsModal";
import { GuideModal } from "./GuideModal";
import { HelpModal } from "./HelpModal";
import { LogDoctorModal } from "./LogDoctorModal";
import { SettingsPanel } from "./SettingsPanel";

const addonsController = { addons: [], loaded: true, error: null } as unknown as AddonsController;

const MODALS: [string, (onClose: () => void) => ReactElement][] = [
  ["help", (onClose) => <HelpModal onClose={onClose} onOpenGuide={vi.fn()} />],
  ["guide", (onClose) => <GuideModal onClose={onClose} />],
  ["settings", (onClose) => <SettingsPanel onClose={onClose} />],
  [
    "Log Doctor",
    (onClose) => (
      <LogDoctorModal
        initialService={ServiceType.MySQL}
        services={{}}
        appPaths={null}
        onClose={onClose}
        onOpenSettings={vi.fn()}
        onStartPhp={vi.fn()}
      />
    ),
  ],
  [
    "add-ons",
    (onClose) => (
      <AddonsModal
        controller={addonsController}
        onClose={onClose}
        openExternal={vi.fn()}
        openFolder={vi.fn()}
        initialTab="services"
      />
    ),
  ],
];

describe("modal backdrop", () => {
  beforeEach(() => {
    usePreferencesStore.getState().setLanguage("en");
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockReturnValue(new Promise(() => {}));
  });

  // Pressing inside the window and releasing outside it (selecting text) makes
  // the browser send the click to their common parent, not to the backdrop.
  it.each(MODALS)("keeps %s open when a drag ends outside it", (_name, modal) => {
    const onClose = vi.fn();
    render(modal(onClose));
    const dialog = screen.getByRole("dialog");

    fireEvent.click(dialog.parentElement as HTMLElement);
    fireEvent.click(dialog);

    expect(onClose).not.toHaveBeenCalled();
  });

  it.each(MODALS)("closes %s on a click outside it", (_name, modal) => {
    const onClose = vi.fn();
    render(modal(onClose));

    fireEvent.click(screen.getByTestId("modal-backdrop"));

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it.each(MODALS)("moves focus into %s and back when it closes", (_name, modal) => {
    const opener = document.body.appendChild(document.createElement("button"));
    opener.focus();
    const { unmount } = render(modal(vi.fn()));
    expect(screen.getByRole("dialog").contains(document.activeElement)).toBe(true);
    unmount();
    expect(document.activeElement).toBe(opener);
    opener.remove();
  });
});
