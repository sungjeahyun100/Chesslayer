import { PieceImage } from "../PieceImage";
import type { OwnedPieceView } from "../types";
import type { FormationDragController } from "./useFormationDrag";

export function HubInventoryDock({
  pieces,
  drag,
}: {
  pieces: OwnedPieceView[];
  drag: FormationDragController;
}) {
  const available = pieces.filter((piece) => !piece.deployed);
  if (available.length === 0) return null;

  return (
    <section className="hub-inventory-dock" aria-label="미배치 기물">
      <strong>미배치 <span>{available.length}</span>기</strong>
      <div className="hub-inventory-items">
        {available.map((piece) => {
          const label = [
            `${piece.name} (ID ${piece.id})`,
            ...piece.random_abilities.map((ability) => ability.name),
          ].join(" · ");
          return (
            <button
              key={piece.id}
              type="button"
              className="hub-inventory-piece"
              data-owned-piece-id={piece.id}
              aria-label={label}
              title={label}
              aria-pressed={drag.selectedJoinId === piece.id || drag.draggingOwnedId === piece.id}
              disabled={drag.busy || drag.pendingAction !== null}
              onPointerDown={(event) => drag.startJoinDrag(event, piece)}
              onDragStart={(event) => event.preventDefault()}
              onClick={(event) => {
                if (!drag.consumeSuppressedClick()) drag.selectInventoryPiece(piece, event.currentTarget);
              }}
            >
              <PieceImage pieceKey={piece.key} name={piece.name} />
            </button>
          );
        })}
      </div>
    </section>
  );
}
