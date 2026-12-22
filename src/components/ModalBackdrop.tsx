import { useEffect, useRef } from "react";
import { useTranslation } from "../stores/preferencesStore";

/**
 * The area around a modal that closes it on click. It sits behind the window as
 * its own element, so only a click that starts and ends on it counts: selecting
 * text and releasing outside the window must not close it. Out of the Tab order,
 * because Esc and the header's close button already cover the keyboard.
 *
 * It also moves the keyboard focus into the window that follows it, and back to
 * where it was on close; otherwise Tab keeps walking the page underneath.
 */
export function ModalBackdrop({ onClose }: Readonly<{ onClose: () => void }>) {
  const { t } = useTranslation();
  const backdrop = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const previous = document.activeElement;
    const dialog = backdrop.current?.nextElementSibling;
    if (dialog instanceof HTMLElement && !dialog.contains(previous)) {
      dialog.tabIndex = -1;
      dialog.focus({ preventScroll: true });
    }
    return () => {
      if (previous instanceof HTMLElement && previous.isConnected) {
        previous.focus({ preventScroll: true });
      }
    };
  }, []);
  return (
    <button
      ref={backdrop}
      type="button"
      className="modal-dismiss"
      tabIndex={-1}
      onClick={onClose}
      aria-label={t.close}
      data-testid="modal-backdrop"
    />
  );
}
