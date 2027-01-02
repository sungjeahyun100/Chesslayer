import { squareName } from "../board/ChessBoard";
import { PieceImage } from "../PieceImage";
import { StatusEditorList } from "./StatusEditorList";
import type { DebugCatalog, DebugPieceEntry, DebugStatusEntry, EditorRosterPiece } from "./types";

export function PieceConfigPopover({
  piece,
  debugCatalog,
  onAbilities,
  pieceMeta,
  isRoyal,
  canRemove,
  statuses,
  statusCatalog,
  carriedHealth,
  carriedAttack,
  onToggleAlive,
  onMakeRoyal,
  onRemove,
  onSetStatus,
  onSetCarriedHealth,
  onSetCarriedAttack,
  onClose,
}: {
  piece: EditorRosterPiece;
  debugCatalog: DebugCatalog;
  onAbilities: (ids: string[]) => void;
  pieceMeta: DebugPieceEntry | undefined;
  isRoyal: boolean;
  canRemove: boolean;
  statuses: Record<string, number>;
  statusCatalog: DebugStatusEntry[];
  carriedHealth: [number, number] | undefined;
  carriedAttack: number | undefined;
  onToggleAlive: () => void;
  onMakeRoyal: () => void;
  onRemove: () => void;
  onSetStatus: (statusId: string, stacks: number) => void;
  onSetCarriedHealth: (next: [number, number] | undefined) => void;
  onSetCarriedAttack: (next: number | undefined) => void;
  onClose: () => void;
}) {
  const ids = piece.random_abilities;
  const limit = debugCatalog.max_random_abilities_per_piece;
  const cell = piece.rank * 8 + piece.file;
  const square = squareName(cell);

  return (
    <aside className="ed-piece-popover" aria-label={`${pieceMeta?.name ?? "기물"} 설정 카드`}>
      <div className="ed-popover-head">
        <div className="ed-popover-title">
          <PieceImage pieceKey={pieceMeta?.key ?? "pawn"} owner={0} name={pieceMeta?.name} />
          <div>
            <div className="ed-popover-name-row">
              <strong>{pieceMeta?.name ?? "알 수 없는 기물"}</strong>
              <span className="ed-coord-chip">{square}</span>
              {isRoyal && <span className="ed-royal-chip">★ 로얄</span>}
              {!piece.alive && <span className="ed-dead-chip">사망</span>}
            </div>
            {pieceMeta?.description && <p>{pieceMeta.description}</p>}
          </div>
        </div>
        <button type="button" className="ed-close-btn" aria-label="기물 설정 닫기" onClick={onClose}>✕</button>
      </div>

      <div className="ed-popover-actions">
        <button
          type="button"
          className={`ed-action-chip${piece.alive ? " is-alive" : " is-dead"}`}
          disabled={isRoyal && piece.alive}
          title={isRoyal && piece.alive ? "로얄 기물은 사망 상태로 바꿀 수 없어요." : undefined}
          onClick={onToggleAlive}
        >
          {piece.alive ? "생존 중 · 사망으로 전환" : "사망 상태 · 생존으로 복귀"}
        </button>
        <button
          type="button"
          className={`ed-action-chip${isRoyal ? " is-selected" : ""}`}
          disabled={!piece.alive || isRoyal}
          title={!piece.alive ? "생존한 기물만 로얄로 지정할 수 있어요." : undefined}
          onClick={onMakeRoyal}
        >
          {isRoyal ? "★ 현재 로얄" : "★ 로얄 지정"}
        </button>
        <button
          type="button"
          className="ed-action-chip is-danger"
          disabled={!canRemove}
          title={!canRemove ? "최소 1기의 생존 기물은 남아 있어야 해요." : undefined}
          onClick={onRemove}
        >
          제거
        </button>
      </div>
      {isRoyal && piece.alive && (
        <p className="ed-inline-hint">다른 생존 기물을 로얄로 지정하면 이 기물도 사망 상태로 전환할 수 있어요.</p>
      )}

      <div className="ed-popover-section ed-abilities">
        <h4>랜덤 능력 · {ids.length}/{limit}</h4>
        <select aria-label="랜덤 능력 추가" value="" disabled={ids.length >= limit}
          onChange={(event) => onAbilities([...ids, event.target.value])}>
          <option value="" disabled>{ids.length >= limit ? "최대 개수 도달" : "랜덤 능력 추가"}</option>
          {debugCatalog.random_abilities.filter((ability) => !ids.includes(ability.id)).map((ability) => (
            <option key={ability.id} value={ability.id}>{ability.icon} {ability.name}</option>
          ))}
        </select>
        {ids.map((id) => {
          const ability = debugCatalog.random_abilities.find((entry) => entry.id === id);
          return (
            <div className="ed-status-row is-assigned" key={id}>
              <div className="ed-status-info">
                <strong>{ability?.icon} {ability?.name ?? id}</strong>
                <small>{ability?.description}</small>
              </div>
              <button type="button" className="ed-btn-ghost" aria-label={`${ability?.name ?? id} 제거`}
                onClick={() => onAbilities(ids.filter((item) => item !== id))}>제거</button>
            </div>
          );
        })}
      </div>
      <div className="ed-popover-section">
        <h4>초기 상태이상</h4>
        <StatusEditorList
          catalog={statusCatalog}
          getStacks={(id) => statuses[id] ?? 0}
          onChange={(id, stacks) => onSetStatus(id, stacks)}
        />
      </div>

      <details className="ed-popover-growth">
        <summary>전투 계승 능력치 · 특수 상태</summary>
        <div className="ed-growth-grid">
          <div className="ed-growth-row">
            <span>계승 체력</span>
            {carriedHealth ? (
              <div className="ed-stepper-group">
                <label>
                  현재
                  <div className="ed-stepper">
                    <button type="button" onClick={() => onSetCarriedHealth([Math.max(1, carriedHealth[0] - 1), carriedHealth[1]])}>−</button>
                    <span>{carriedHealth[0]}</span>
                    <button type="button" onClick={() => onSetCarriedHealth([Math.min(carriedHealth[1], carriedHealth[0] + 1), carriedHealth[1]])}>+</button>
                  </div>
                </label>
                <label>
                  최대
                  <div className="ed-stepper">
                    <button type="button" onClick={() => {
                      const nextMax = Math.max(1, carriedHealth[1] - 1);
                      onSetCarriedHealth([Math.min(carriedHealth[0], nextMax), nextMax]);
                    }}>−</button>
                    <span>{carriedHealth[1]}</span>
                    <button type="button" onClick={() => onSetCarriedHealth([carriedHealth[0], carriedHealth[1] + 1])}>+</button>
                  </div>
                </label>
                <button type="button" className="ed-btn-ghost" onClick={() => onSetCarriedHealth(undefined)}>초기화</button>
              </div>
            ) : (
              <button type="button" className="ed-btn-soft" onClick={() => onSetCarriedHealth([3, 3])}>직접 설정</button>
            )}
          </div>

          <div className="ed-growth-row">
            <span>계승 공격력 보너스</span>
            <div className="ed-stepper">
              <button type="button" onClick={() => {
                const next = (carriedAttack ?? 0) - 1;
                onSetCarriedAttack(next === 0 ? undefined : next);
              }}>−</button>
              <span>{carriedAttack ?? 0}</span>
              <button type="button" onClick={() => {
                const next = (carriedAttack ?? 0) + 1;
                onSetCarriedAttack(next === 0 ? undefined : next);
              }}>+</button>
            </div>
          </div>

        </div>
      </details>
    </aside>
  );
}
