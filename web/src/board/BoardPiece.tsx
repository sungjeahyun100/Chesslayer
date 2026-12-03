import type { Piece } from "../types";
import type { StatusKind } from "../game/statusVisuals";
import { PieceImage } from "../PieceImage";
import { StatusBadges } from "./StatusBadges";

export function BoardPiece({
  piece,
  focused = false,
  previewKey,
  onSelect,
  onHoverStatus,
  dragGhost = false,
  noTransition = false,
}: {
  piece: Piece;
  focused?: boolean;
  previewKey?: string;
  onSelect?: () => void;
  onHoverStatus?: (kind: StatusKind | null) => void;
  dragGhost?: boolean;
  noTransition?: boolean;
}) {
  return (
    <span
      className={`piece owner-${piece.owner} ${piece.royal ? "royal-piece" : ""} ${piece.ward ? "warded" : ""} ${focused ? "rest-focused" : ""} ${dragGhost ? "drag-ghost" : ""} ${noTransition ? "no-transition" : ""}`}
      style={{
        left: `${(piece.cell % 8) * 12.5}%`,
        top: `${Math.floor(piece.cell / 8) * 12.5}%`,
      }}
      data-piece-id={piece.id}
      data-cell={piece.cell}
      aria-hidden="true"
    >
      <PieceImage pieceKey={previewKey || piece.key} owner={piece.owner} />
      {piece.stats && <span className="piece-stats"><span>⚔{piece.stats.attack}</span><span>♥{piece.stats.health}</span><span>↪{piece.stats.move_rights}</span></span>}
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
      <StatusBadges piece={piece} onSelect={onSelect} onHoverStatus={onHoverStatus} />
      {piece.temporary_upgrade && <span className="temporary-mark" title="일시 강화 · 이번 전투 한정">↑</span>}
      {piece.self_defense && <span className="self-defense-mark">◆</span>}
      {piece.limiter && <span className="limiter-mark" title={`리미터 해제: 남은 이동 ${piece.limiter.moves_left}회 · 0회가 되면 사망하고 턴 종료`}>{piece.limiter.moves_left}</span>}
    </span>
  );
}
