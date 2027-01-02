import { useMemo } from "react";
import { BoardSquare, ChessBoard, squareName } from "../board/ChessBoard";
import { PieceImage } from "../PieceImage";
import { getStatusMeta } from "./statusMetadata";
import type { DebugPieceEntry, DebugStatusEntry, EditorRosterPiece } from "./types";

export function FormationBoard({
  roster,
  kingId,
  statuses,
  pieceCatalog,
  statusCatalog,
  selectedPieceId,
  brushKind,
  onSelectPiece,
  onPlaceBrush,
  onMoveOrSwapPiece,
  onReplaceKind,
  onImportLobby,
  onResetDefault,
  onKeepOnlyRoyal,
  onClearBrush,
}: {
  roster: EditorRosterPiece[];
  kingId: number;
  statuses: Record<number, Record<string, number>>;
  pieceCatalog: DebugPieceEntry[];
  statusCatalog: DebugStatusEntry[];
  selectedPieceId: number | null;
  brushKind: number | null;
  onSelectPiece: (id: number | null) => void;
  onPlaceBrush: (file: number, rank: number, kind: number) => void;
  onMoveOrSwapPiece: (pieceId: number, targetFile: number, targetRank: number) => void;
  onReplaceKind: (pieceId: number, nextKind: number) => void;
  onImportLobby: () => void;
  onResetDefault: () => void;
  onKeepOnlyRoyal: () => void;
  onClearBrush: () => void;
}) {
  const pieceMap = useMemo(
    () => new Map(pieceCatalog.map((entry) => [entry.kind, entry])),
    [pieceCatalog],
  );
  const statusMap = useMemo(
    () => new Map(statusCatalog.map((entry) => [entry.id, getStatusMeta(entry)])),
    [statusCatalog],
  );
  const byCell = useMemo(() => {
    const map = new Map<number, EditorRosterPiece>();
    for (const piece of roster) {
      map.set(piece.rank * 8 + piece.file, piece);
    }
    return map;
  }, [roster]);

  const aliveCount = roster.filter((piece) => piece.alive).length;
  const deadCount = roster.length - aliveCount;
  const brushPiece = brushKind !== null ? pieceMap.get(brushKind) : undefined;
  const royalPiece = roster.find((piece) => piece.id === kingId);
  const royalMeta = royalPiece ? pieceMap.get(royalPiece.kind) : undefined;

  return (
    <div className="ed-formation-board-wrap">
      <div className="ed-board-bar">
        <div className="ed-board-summary">
          <span>생존 <strong>{aliveCount}</strong>기</span>
          {deadCount > 0 && <span>사망 <strong>{deadCount}</strong>기</span>}
          {royalMeta && <span>★ 로얄: <strong>{royalMeta.name}</strong></span>}
        </div>
        <div className="ed-board-actions">
          <button type="button" className="ed-btn-soft" onClick={onImportLobby}>로비 출정 진형 불러오기</button>
          <button type="button" className="ed-btn-soft" onClick={onResetDefault}>기본 편성</button>
          <button type="button" className="ed-btn-soft" disabled={roster.length <= 1} onClick={onKeepOnlyRoyal}>로얄만 남기기</button>
        </div>
      </div>

      {brushPiece && (
        <div className="ed-brush-banner" role="status">
          <PieceImage pieceKey={brushPiece.key} owner={0} name={brushPiece.name} />
          <span><strong>{brushPiece.name}</strong> 배치 모드 · 빈 칸을 클릭해 배치하거나 기존 기물 위에 드롭해 교체하세요.</span>
          <button type="button" className="ed-btn-ghost" onClick={onClearBrush}>취소</button>
        </div>
      )}

      <div className="board-frame ed-editor-board-frame">
        <div className="rank-labels">
          {"87654321".split("").map((r) => (
            <span key={r}>{r}</span>
          ))}
        </div>
        <div className="board-stage">
          <ChessBoard
            role="group"
            aria-label="아군 편성 체스판"
            className={brushPiece ? "is-brush-active" : ""}
            renderSquare={(cell) => {
              const file = cell % 8;
              const rank = Math.floor(cell / 8);
              const piece = byCell.get(cell);
              const pieceMeta = piece ? pieceMap.get(piece.kind) : undefined;
              const selected = piece && piece.id === selectedPieceId;
              const isRoyal = piece && piece.id === kingId;
              const pieceStatuses = piece
                ? Object.entries(statuses[piece.id] ?? {}).filter(([, stacks]) => stacks > 0)
                : [];

              return (
                <BoardSquare
                  key={cell}
                  cell={cell}
                  className={`${selected ? "selected" : ""} ${brushPiece && !piece ? "ed-drop-hint" : ""}`}
                  aria-label={`${squareName(cell)} ${piece ? `${pieceMeta?.name ?? "기물"}${piece.alive ? "" : " (사망)"}${isRoyal ? " 로얄" : ""}` : "빈 칸"}`}
                  onClick={() => {
                    if (piece) {
                      onSelectPiece(selected ? null : piece.id);
                    } else if (brushKind !== null) {
                      onPlaceBrush(file, rank, brushKind);
                    } else {
                      onSelectPiece(null);
                    }
                  }}
                  onDragOver={(event) => {
                    if (
                      event.dataTransfer.types.includes("application/x-chesslayer-piece-kind") ||
                      event.dataTransfer.types.includes("application/x-chesslayer-roster-id")
                    ) {
                      event.preventDefault();
                      event.dataTransfer.dropEffect = event.dataTransfer.types.includes("application/x-chesslayer-roster-id")
                        ? "move"
                        : "copy";
                    }
                  }}
                  onDrop={(event) => {
                    event.preventDefault();
                    const rosterRaw = event.dataTransfer.getData("application/x-chesslayer-roster-id");
                    if (rosterRaw) {
                      const movedId = Number(rosterRaw);
                      if (Number.isFinite(movedId)) {
                        onMoveOrSwapPiece(movedId, file, rank);
                      }
                      return;
                    }
                    const kindRaw = event.dataTransfer.getData("application/x-chesslayer-piece-kind");
                    if (kindRaw) {
                      const nextKind = Number(kindRaw);
                      if (Number.isFinite(nextKind)) {
                        if (piece) onReplaceKind(piece.id, nextKind);
                        else onPlaceBrush(file, rank, nextKind);
                      }
                    }
                  }}
                >
                  {piece && (
                    <span
                      className={`ed-board-piece${piece.alive ? "" : " is-dead"}${isRoyal ? " is-royal" : ""}`}
                      draggable
                      onDragStart={(event) => {
                        event.stopPropagation();
                        event.dataTransfer.setData("application/x-chesslayer-roster-id", String(piece.id));
                        event.dataTransfer.effectAllowed = "move";
                      }}
                    >
                      <PieceImage pieceKey={pieceMeta?.key ?? "pawn"} owner={0} name={pieceMeta?.name} />
                      {isRoyal && <span className="royal-mark" aria-hidden="true">★</span>}
                      {!piece.alive && <span className="ed-dead-badge">사망</span>}
                      {pieceStatuses.length > 0 && (
                        <span className={`board-statuses${pieceStatuses.length > 4 ? " dense" : ""}`} aria-hidden="true">
                          {pieceStatuses.slice(0, 6).map(([statusId, stacks]) => {
                            const meta = statusMap.get(statusId);
                            return (
                              <span
                                key={statusId}
                                className="board-status"
                                style={{ background: meta?.color ?? "#526d63" }}
                              >
                                <span className="board-status-icon">{meta?.icon ?? "•"}</span>
                                {stacks > 1 && <span className="board-status-count">{stacks}</span>}
                              </span>
                            );
                          })}
                        </span>
                      )}
                    </span>
                  )}
                </BoardSquare>
              );
            }}
          />
        </div>
        <div className="file-labels">
          {"abcdefgh".split("").map((f) => (
            <span key={f}>{f}</span>
          ))}
        </div>
      </div>
      <p className="ed-board-tip">
        보드 기물을 클릭하면 생존·로얄·랜덤 능력·상태이상을 편집할 수 있고, 칸끼리 드래그해 자리를 옮기거나 맞바꿀 수 있습니다.
      </p>
    </div>
  );
}
