import { useTranslation } from "../stores/preferencesStore";

/**
 * The area around a modal that closes it on click. It sits behind the window as
 * its own element, so only a click that starts and ends on it counts: selecting
 * text and releasing outside the window must not close it. Out of the Tab order,
 * because Esc and the header's close button already cover the keyboard.
 */
export function ModalBackdrop({ onClose }: Readonly<{ onClose: () => void }>) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      className="modal-dismiss"
      tabIndex={-1}
      onClick={onClose}
      aria-label={t.close}
      data-testid="modal-backdrop"
    />
  );
}
