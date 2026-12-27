import { useLayoutEffect, useRef } from "react";
import type { MoveView } from "../types";
import { cellSquareName } from "./boardCoords";

export function AmbushPicker({ options, onChoose, onCancel }: {
  options: MoveView[];
  onChoose: (move: MoveView) => void;
  onCancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const square = cellSquareName(options[0].to);
  useLayoutEffect(() => {
    const picker = dialog.current!;
    const target = picker.parentElement?.querySelector<HTMLButtonElement>(
      `[data-square="${square}"], [data-subspace-cell="${options[0].to}"]`,
    );
    picker.showModal();
    return () => {
      picker.close();
      requestAnimationFrame(() => target?.focus({ preventScroll: true }));
    };
  }, [options, square]);

  return (
    <dialog ref={dialog} className="promotion-picker ambush-picker" aria-label="행마 선택"
      onCancel={(event) => { event.preventDefault(); onCancel(); }}>
      <div className="promotion-heading">
        <strong>{square} · 행마 선택</strong>
        <button type="button" className="text-button" onClick={onCancel}>취소 · Esc</button>
      </div>
      <div className="promotion-options">
        {options.map((move) => (
          <button type="button" key={move.ambush_target ?? move.promotion?.key ?? "move"} onClick={() => onChoose(move)}>
            <strong>{move.ambush_label ?? (move.promotion ? `${move.promotion.name} 승격` : "일반 이동")}</strong>
            {move.mana_cost != null && <span>행마 마나 {move.mana_cost}</span>}
          </button>
        ))}
      </div>
    </dialog>
  );
}
