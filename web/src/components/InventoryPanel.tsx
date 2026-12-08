import { cellSquareName } from "../board/boardCoords";
import type { GameInput } from "../game/useGameInput";
import type { ItemTarget, Snapshot } from "../types";
import { ItemIcon } from "../ContentArt";

function targetName(state: Snapshot, target: ItemTarget) {
  if (target.type === "none") return "대상 없이 사용";
  if (target.type === "cell") return `${cellSquareName(target.cell, state.subspace?.cells)} 칸`;
  const piece = state.pieces.find((entry) => entry.id === target.id)
    ?? state.rest_options.find((entry) => entry.id === target.id);
  if (!piece) return `기물 #${target.id}`;
  return piece.cell === null ? piece.name : `${piece.name} · ${cellSquareName(piece.cell, state.subspace?.cells)}`;
}

export function InventoryPanel({ state, input, readOnly = false }: { state: Snapshot; input: GameInput; readOnly?: boolean }) {
  if (!state.inventory.length) return null;
  const { activeItem, policy } = input;
  const allUnusable = !readOnly && state.inventory.every((item) => !item.usable);
  return <section className="inventory-panel" aria-label="소모품">
    <h3>소모품</h3>
    <ul className="inventory-items">
      {state.inventory.map((item) => <li key={item.id}>{readOnly
        ? <div className="inventory-summary" title={item.description}>
            <ItemIcon image={item.image} /><span>{item.name}</span><small>{item.quantity}개</small>
          </div>
        : (
        <button type="button" title={item.description} disabled={!item.usable || !policy.item}
          aria-pressed={activeItem?.id === item.id} onClick={() => input.chooseItem(item.id)}>
          <ItemIcon image={item.image} /><span>{item.name}</span>
          <small>{item.quantity}개{!item.usable ? " · 사용 불가" : ""}</small>
        </button>)}</li>)}
    </ul>
    {allUnusable && <p className="inventory-phase-note">현재 단계에서는 사용할 수 없습니다.</p>}
    {!readOnly && activeItem && <div className="inventory-targets">
      <p role="status">{activeItem.name} 대상을 선택하세요.</p>
      <div>
        {activeItem.targets.map((target) => {
          const label = targetName(state, target);
          const key = target.type === "piece" ? `piece:${target.id}`
            : target.type === "cell" ? `cell:${target.cell}` : "none";
          return <button key={key} type="button" disabled={!policy.item || !activeItem.usable}
            aria-label={`${activeItem.name} 사용 · ${label}`} onClick={() => input.useItemOnTarget(target)}>
            {label}
          </button>;
        })}
      </div>
      <button type="button" className="text-button" disabled={!policy.item} onClick={input.reset}>취소 Esc</button>
    </div>}
  </section>;
}
