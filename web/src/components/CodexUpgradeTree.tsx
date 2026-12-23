import { useEffect, useId, useRef } from "react";
import { createPortal } from "react-dom";
import type { buildCodexUpgradeTree } from "./codexUpgradeGraph";
import { UpgradeTreeMap } from "./UpgradeTreeCanvas";

const FOCUSABLE_SELECTOR =
  'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';

export function CodexUpgradeTree({
  data,
  onSelect,
}: {
  data: NonNullable<ReturnType<typeof buildCodexUpgradeTree>>;
  onSelect?: (id: string) => void;
}) {
  return (
    <UpgradeTreeMap
      piece={data.piece}
      tree={data.tree}
      view={{ mode: "codex", nodes: data.nodes, edgeStates: data.edgeStates }}
      onSelectNode={(kind) => {
        if (kind !== null && kind !== data.piece.kind) onSelect?.(String(kind));
      }}
    />
  );
}

export function CodexUpgradeTreeModal({
  data,
  faction = "ally",
  onSelect,
  onClose,
}: {
  data: NonNullable<ReturnType<typeof buildCodexUpgradeTree>>;
  faction?: "ally" | "enemy" | "neutral";
  onSelect?: (id: string) => void;
  onClose: () => void;
}) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    closeBtnRef.current?.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onCloseRef.current();
        return;
      }

      if (event.key === "Tab") {
        const dialog = dialogRef.current;
        if (!dialog) return;
        const focusable = Array.from(dialog.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));
        if (focusable.length === 0) {
          event.preventDefault();
          return;
        }
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        const active = document.activeElement as HTMLElement | null;

        if (event.shiftKey) {
          if (!active || !dialog.contains(active) || active === first) {
            event.preventDefault();
            last.focus();
          }
        } else if (!active || !dialog.contains(active) || active === last) {
          event.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, []);

  return createPortal(
    <div
      className="codex-tree-modal-backdrop"
      data-codex-tree-modal="true"
      data-faction={faction}
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        ref={dialogRef}
        className="codex-tree-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <header className="codex-tree-modal-header">
          <div className="codex-tree-modal-heading">
            <span className="codex-tree-modal-eyebrow">UPGRADE TREE</span>
            <h2 id={titleId} className="codex-tree-modal-title">
              {data.piece.name} · 승급 · 진화 경로
            </h2>
          </div>
          <button
            ref={closeBtnRef}
            type="button"
            className="inspection-close codex-tree-modal-close"
            aria-label="트리 닫기"
            onClick={onClose}
          >
            <span>닫기</span>
            <span aria-hidden="true">×</span>
          </button>
        </header>
        <div className="codex-tree-modal-body">
          <CodexUpgradeTree data={data} onSelect={onSelect} />
        </div>
      </div>
    </div>,
    document.body,
  );
}
