import { useMemo, type PointerEvent as ReactPointerEvent } from "react";
import type { CompendiumPiece } from "../Compendium";
import { cellSquareName } from "../board/boardCoords";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import { PieceImage } from "../PieceImage";
import type { OwnedPieceView, Piece, ProfileSnapshot } from "../types";
import type { FormationDragController } from "./useFormationDrag";

export function HubInventoryDock({
  snapshot,
  compendiumPieces,
  drag,
  onInspectPiece,
  onHoverPiece,
  onOpenInventory,
  onOpenSacrifice,
  onOpenEnhancement,
}: {
  snapshot: ProfileSnapshot | null;
  compendiumPieces: CompendiumPiece[];
  drag: FormationDragController;
  onInspectPiece: (piece: Piece, rect: DOMRect | null, lookupSelector: string) => void;
  onHoverPiece: (piece: Piece | null) => void;
  onOpenInventory?: () => void;
  onOpenSacrifice?: () => void;
  onOpenEnhancement?: () => void;
}) {
  const compendiumByKind = useMemo(
    () => new Map(compendiumPieces.map((entry) => [entry.kind, entry])),
    [compendiumPieces],
  );

  const inventory = snapshot?.inventory ?? [];
  const joinContracts = snapshot?.currencies.join_contracts ?? 0;
  const deployedCellByOwnedId = useMemo(() => {
    const map = new Map<number, number>();
    for (const slot of snapshot?.starting_position ?? []) {
      if (slot.owned_piece_id !== null) {
        map.set(slot.owned_piece_id, slot.cell);
      }
    }
    return map;
  }, [snapshot?.starting_position]);

  const toInspectPiece = (owned: OwnedPieceView): Piece => {
    const spec = compendiumByKind.get(owned.kind);
    const deployedCell = deployedCellByOwnedId.get(owned.id);
    return buildSyntheticInspectPiece({
      id: 850000 + owned.id,
      kind: owned.kind,
      key: owned.key,
      name: owned.name,
      description: spec?.description ?? "",
      square: deployedCell !== undefined ? `${cellSquareName(deployedCell).toUpperCase()} 배치됨` : "영구 인벤토리",
      cell: deployedCell ?? 35,
      spec,
      randomAbilities: owned.random_abilities,
    });
  };

  return (
    <aside className="expedition-recruit-dock hub-inventory-dock" aria-label="영구 인벤토리">
      <div className="expedition-recruit-dock-head">
        <h3>영구 인벤토리</h3>
        <span className={`expedition-recruit-badge ${joinContracts === 0 ? "is-shortage" : ""}`}>
          보유 {inventory.length}기
        </span>
      </div>

      {inventory.length === 0 ? (
        <p className="expedition-recruit-status-note hub-inventory-empty">
          영구 인벤토리에 보관 중인 기물이 없습니다.
        </p>
      ) : (
        <div className="hub-inventory-list" role="group" aria-label="보유 기물 목록">
          {inventory.map((owned) => {
            const deployedCell = deployedCellByOwnedId.get(owned.id);
            const canDeploy = !owned.deployed && joinContracts > 0;
            const shortage = !owned.deployed && joinContracts <= 0;
            const isSelected = drag.selectedJoinId === owned.id;
            const isDraggingThis = drag.draggingOwnedId === owned.id;
            const isConfirmingThis =
              drag.pendingAction?.kind === "join" && drag.pendingAction.piece.id === owned.id;
            const inspectPiece = toInspectPiece(owned);

            const statusText = owned.deployed
              ? deployedCell !== undefined
                ? `${cellSquareName(deployedCell).toUpperCase()} 배치됨`
                : "배치됨"
              : shortage
                ? "계약서 부족"
                : "보드로 드래그해 합류";

            return (
              <button
                key={owned.id}
                type="button"
                data-owned-piece-id={owned.id}
                data-piece-kind={owned.kind}
                data-deployed={owned.deployed ? "true" : undefined}
                data-shortage={shortage ? "true" : undefined}
                aria-pressed={isSelected}
                aria-label={`${owned.name} · ${statusText}`}
                className={[
                  "hub-inventory-item",
                  isSelected ? "is-selected" : "",
                  isDraggingThis ? "is-dragging" : "",
                  isConfirmingThis ? "is-confirming" : "",
                  owned.deployed ? "is-deployed" : "",
                  shortage ? "is-shortage" : "",
                  canDeploy ? "is-draggable" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                onPointerDown={(event: ReactPointerEvent<HTMLButtonElement>) => {
                  if (!canDeploy) return;
                  drag.startJoinDrag(event, owned);
                }}
                onDragStart={(event) => event.preventDefault()}
                onClick={(event) => {
                  if (drag.consumeSuppressedClick()) return;
                  drag.selectInventoryPiece(owned, event.currentTarget);
                }}
                onMouseEnter={() => onHoverPiece(inspectPiece)}
                onMouseLeave={() => onHoverPiece(null)}
                onFocus={() => onHoverPiece(inspectPiece)}
                onBlur={() => onHoverPiece(null)}
                onContextMenu={(event) => {
                  event.preventDefault();
                  const img =
                    event.currentTarget.querySelector<HTMLElement>(".piece-image")
                    ?? event.currentTarget;
                  onInspectPiece(
                    inspectPiece,
                    img.getBoundingClientRect(),
                    `[data-owned-piece-id="${owned.id}"] .piece-image`,
                  );
                }}
              >
                <span className="hub-inventory-thumb">
                  <PieceImage pieceKey={owned.key} owner={0} name={owned.name} />
                </span>
                <span className="hub-inventory-meta">
                  <strong>{owned.name}</strong>
                  <small>
                    {statusText}
                    {owned.random_abilities.length > 0
                      ? ` · ${owned.random_abilities.map((a) => a.name).join(", ")}`
                      : ""}
                  </small>
                </span>
              </button>
            );
          })}
        </div>
      )}

      <p className="expedition-recruit-status-note">
        {joinContracts <= 0
          ? "합류 계약서가 0장입니다. 보유 기물을 보드에 합류시키려면 합류 계약서 1장이 필요합니다."
          : "미배치 기물을 보드 빈 칸으로 드래그하면 합류 계약서 1장을 사용해 합류시킬 수 있습니다."}
      </p>

      {(onOpenInventory || onOpenSacrifice || onOpenEnhancement) && (
        <div className="hub-dock-actions">
          {onOpenInventory && (
            <button type="button" className="secondary" onClick={onOpenInventory}>
              인벤토리 보드 열기 →
            </button>
          )}
          {onOpenSacrifice && (
            <button type="button" className="secondary" onClick={onOpenSacrifice}>
              제물방 이동 →
            </button>
          )}
          {onOpenEnhancement && (
            <button type="button" className="secondary" onClick={onOpenEnhancement}>
              강화방 이동 →
            </button>
          )}
        </div>
      )}
    </aside>
  );
}
