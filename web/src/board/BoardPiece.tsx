import type { CSSProperties } from "react";
import type { Piece } from "../types";
import type { StatusKind } from "../game/statusVisuals";
import { PieceImage } from "../PieceImage";
import { StatusBadges } from "./StatusBadges";
import { cellTopLeftPercent, isSubspaceCell, type SubspaceCellCoord } from "./boardCoords";

export function BoardPiece({
  piece,
  usesMoveRights,
  focused = false,
  previewKey,
  onSelect,
  onHoverStatus,
  dragGhost = false,
  noTransition = false,
  inspectHidden = false,
  subspaceCells,
  positionStyle,
  recoil,
}: {
  piece: Piece;
  usesMoveRights: boolean;
  focused?: boolean;
  previewKey?: string;
  onSelect?: () => void;
  onHoverStatus?: (kind: StatusKind | null) => void;
  dragGhost?: boolean;
  noTransition?: boolean;
  inspectHidden?: boolean;
  subspaceCells?: SubspaceCellCoord[];
  positionStyle?: { left: string; top: string };
  recoil?: { x: number; y: number; heavy?: boolean };
}) {
  const overhealed = Boolean(piece.stats && piece.stats.health > piece.stats.max_health);
  const inSubspace = isSubspaceCell(piece.cell);
  const activeCooldowns = (piece.ability_cooldowns ?? []).filter((cd) => cd.remaining > 0);
  const baseStyle = positionStyle ?? cellTopLeftPercent(piece.cell, subspaceCells);
  const style: CSSProperties = recoil
    ? ({
        ...baseStyle,
        "--recoil-x": `${recoil.x.toFixed(1)}px`,
        "--recoil-y": `${recoil.y.toFixed(1)}px`,
      } as CSSProperties)
    : baseStyle;
  return (
    <span
      className={`piece owner-${piece.owner} ${piece.royal ? "royal-piece" : ""} ${piece.ward ? "warded" : ""} ${focused ? "rest-focused" : ""} ${dragGhost ? "drag-ghost" : ""} ${noTransition ? "no-transition" : ""} ${inspectHidden ? "inspect-hidden" : ""} ${overhealed ? "overhealed" : ""} ${recoil ? (recoil.heavy ? "combat-recoil combat-recoil-heavy" : "combat-recoil") : ""}`}
      style={style}
      data-piece-id={piece.id}
      data-piece-layer={piece.layer}
      data-cell={piece.cell}
      data-subspace-piece={inSubspace || undefined}
      aria-hidden="true"
    >
      <PieceImage pieceKey={previewKey || (piece.image_key ?? piece.key)} owner={piece.owner} />
      {piece.stats && <span className="piece-stats">
        <span>⚔{piece.stats.attack}</span>
        <span>♥{piece.stats.health}</span>
        {usesMoveRights && <span>↪{piece.stats.move_rights}</span>}
      </span>}
      {piece.stats?.disarmed && <span className="disarmed-mark">비무장</span>}
      {piece.royal && <span className="royal-mark">★</span>}
      {typeof piece.hatch_turns_remaining === "number" && (
        <span
          className="hatch-badge"
          data-hatch-turns={piece.hatch_turns_remaining}
          title={`부화까지 적 턴 종료 ${piece.hatch_turns_remaining}회${piece.stats ? ` · 남은 체력 ${piece.stats.health}` : ""}`}
        >
          부화까지 적 턴 종료 {piece.hatch_turns_remaining}회
        </span>
      )}
      {piece.dice_roll && <span className="dice-mark" title={`주사위 ${piece.dice_roll} · 현재 행마`}>🎲{piece.dice_roll}</span>}
      {activeCooldowns.length > 0 && (
        <span
          className="cooldown-mark"
          data-cooldown={activeCooldowns[0].remaining}
          title={activeCooldowns.map((cd) => `${cd.name} 쿨타임 ${cd.remaining}/${cd.cooldown}턴`).join(" · ")}
        >
          ⏳{activeCooldowns.map((cd) => cd.remaining).join("/")}
        </span>
      )}
      <StatusBadges piece={piece} onSelect={onSelect} onHoverStatus={onHoverStatus} />
      {piece.self_defense && <span className="self-defense-mark">◆</span>}
    </span>
  );
}
