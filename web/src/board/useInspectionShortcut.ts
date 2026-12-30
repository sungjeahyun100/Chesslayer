import { useEffect } from "react";

export function isEditingText(event: KeyboardEvent) {
  const target = event.target;
  return target instanceof HTMLElement && (target.matches("input, textarea") || target.isContentEditable);
}

export function isInspectionKey(event: KeyboardEvent) {
  return !event.repeat && !event.ctrlKey && !event.altKey && !event.metaKey &&
    (event.code === "KeyI" || event.key.toLowerCase() === "i");
}

export function useInspectionShortcut(group: string, inspect: (source: HTMLElement) => void) {
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.defaultPrevented || !isInspectionKey(event) || isEditingText(event)) return;
      if (document.querySelector('dialog[open], [aria-modal="true"], .hub-settings:popover-open')) return;

      // Resolve hover across both boards in the lobby before falling back to selection.
      const source = document.querySelector<HTMLElement>("[data-inspect]:hover")
        ?? document.querySelector<HTMLElement>("[data-inspect][data-inspect-selected]");
      if (!source || source.dataset.inspect !== group || source.closest("[inert]")) return;
      event.preventDefault();
      inspect(source);
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [group, inspect]);
}
