import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";

export function FactoryResetConfirmDialog({
  busy,
  onCancel,
  onConfirm,
}: {
  busy: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const cancelRef = useRef<HTMLButtonElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    cancelRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        if (!busy) onCancel();
        return;
      }
      if (event.key !== "Tab" || !dialogRef.current) return;
      const focusable = [...dialogRef.current.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.body.style.overflow = previousOverflow;
      window.removeEventListener("keydown", onKeyDown, true);
      if (previousFocus?.isConnected) previousFocus.focus();
    };
  }, [busy, onCancel]);

  return createPortal(
    <div
      className="expedition-abandon-overlay factory-reset-overlay"
      onMouseDown={(event) => {
        if (!busy && event.target === event.currentTarget) onCancel();
      }}
    >
      <div
        ref={dialogRef}
        className="expedition-abandon-dialog factory-reset-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="factory-reset-title"
      >
        <h3 id="factory-reset-title">공장 초기화 확인</h3>
        <p>
          프로필, 메타 재화, 해금 기록, 진행 중인 원정, 튜토리얼 상태가 모두 삭제되고 신규 유저 최초 진입 상태로 돌아갑니다. 계속하시겠습니까?
        </p>
        <div className="expedition-abandon-actions">
          <button
            type="button"
            ref={cancelRef}
            className="expedition-abandon-cancel"
            disabled={busy}
            onClick={onCancel}
          >
            취소
          </button>
          <button
            type="button"
            className="expedition-abandon-confirm"
            disabled={busy}
            onClick={onConfirm}
          >
            {busy ? "초기화 중…" : "초기화 실행"}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
