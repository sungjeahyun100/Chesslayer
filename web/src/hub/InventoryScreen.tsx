import { useCallback, useMemo, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { cellSquareName } from "../board/boardCoords";
import { PieceImage } from "../PieceImage";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { OwnedPieceView, ProfileSnapshot } from "../types";

const BOARD_SLOTS = 64;

export function InventoryScreen({
  snapshot,
  compendiumPieces,
  encounterStatuses,
  onOpenSacrifice,
  onOpenEnhancement,
  onBack,
}: {
  snapshot: ProfileSnapshot | null;
  compendiumPieces: CompendiumPiece[];
  encounterStatuses: StatusCatalogEntry[];
  onOpenSacrifice: () => void;
  onOpenEnhancement: () => void;
  onBack: () => void;
}) {
  const inventory = snapshot?.inventory ?? [];
  const totalPages = Math.max(1, Math.ceil(inventory.length / BOARD_SLOTS));
  const [rawPage, setRawPage] = useState(0);
  const page = Math.min(rawPage, totalPages - 1);
  const [selectedPieceId, setSelectedPieceId] = useState<number | null>(null);
  const [inspecting, setInspecting] = useState<{
    owned: OwnedPieceView;
    sourceRect: DOMRect | null;
  } | null>(null);

  const compendiumByKind = useMemo(
    () => new Map(compendiumPieces.map((entry) => [entry.kind, entry])),
    [compendiumPieces],
  );

  const deployedCellByOwnedId = useMemo(() => {
    const map = new Map<number, number>();
    for (const slot of snapshot?.starting_position ?? []) {
      if (slot.owned_piece_id !== null) {
        map.set(slot.owned_piece_id, slot.cell);
      }
    }
    return map;
  }, [snapshot?.starting_position]);

  const pageStart = page * BOARD_SLOTS;
  const pageItems = useMemo(
    () => inventory.slice(pageStart, pageStart + BOARD_SLOTS),
    [inventory, pageStart],
  );

  const selectedPiece: OwnedPieceView | null = useMemo(
    () => inventory.find((piece) => piece.id === selectedPieceId) ?? pageItems[0] ?? null,
    [inventory, pageItems, selectedPieceId],
  );

  const selectedSpec = selectedPiece ? compendiumByKind.get(selectedPiece.kind) : undefined;
  const selectedDeployedCell = selectedPiece ? deployedCellByOwnedId.get(selectedPiece.id) : undefined;

  const inspectedPiece = useMemo(() => {
    if (!inspecting) return null;
    const spec = compendiumByKind.get(inspecting.owned.kind);
    const deployedCell = deployedCellByOwnedId.get(inspecting.owned.id);
    return buildSyntheticInspectPiece({
      id: 870000 + inspecting.owned.id,
      kind: inspecting.owned.kind,
      key: inspecting.owned.key,
      name: inspecting.owned.name,
      description: spec?.description ?? "",
      square:
        deployedCell !== undefined
          ? `${cellSquareName(deployedCell).toUpperCase()} 배치됨`
          : "영구 인벤토리",
      cell: deployedCell ?? 35,
      spec,
      randomAbilities: inspecting.owned.random_abilities,
    });
  }, [compendiumByKind, deployedCellByOwnedId, inspecting]);

  const closeInspection = useCallback(() => setInspecting(null), []);
  const getSourceRect = useCallback(() => inspecting?.sourceRect ?? null, [inspecting]);

  return (
    <main className="inventory-screen" aria-label="영구 인벤토리">
      <header className="main-hub-header">
        <div className="main-hub-title">
          <p className="eyebrow">CHESSLAYER · PERMANENT INVENTORY</p>
          <h1>영구 인벤토리</h1>
          <p className="main-hub-subtitle">
            원정에서 획득한 모든 기물이 보관됩니다. 보관 수량 제한 없이 체스 보드 페이지로 탐색할 수 있습니다.
          </p>
        </div>

        <div className="main-hub-controls">
          <button type="button" className="resume-button" onClick={onOpenSacrifice}>
            제물방
          </button>
          <button type="button" className="resume-button" onClick={onOpenEnhancement}>
            강화방
          </button>
          <button type="button" className="resume-button" onClick={onBack}>
            ← 메인 허브로 돌아가기
          </button>
        </div>
      </header>

      <div className="inventory-layout">
        <section className="inventory-board-panel" aria-label="인벤토리 체스 보드">
          <div className="inventory-board-toolbar">
            <div>
              <strong>보유 기물 {inventory.length}기</strong>
              <span className="inventory-board-hint">
                {inventory.length === 0
                  ? "던전을 클리어해 첫 영구 기물을 획득하세요."
                  : "칸을 클릭해 정보 확인 · 우클릭으로 상세창 열기"}
              </span>
            </div>
            {totalPages > 1 && (
              <div className="inventory-pagination" aria-label="인벤토리 페이지">
                <button
                  type="button"
                  className="text-button"
                  disabled={page <= 0}
                  onClick={() => setRawPage((p) => Math.max(0, p - 1))}
                >
                  이전
                </button>
                <span>
                  {page + 1} / {totalPages} 페이지
                </span>
                <button
                  type="button"
                  className="text-button"
                  disabled={page >= totalPages - 1}
                  onClick={() => setRawPage((p) => Math.min(totalPages - 1, p + 1))}
                >
                  다음
                </button>
              </div>
            )}
          </div>

          <div className="inventory-board-grid" role="grid" aria-label="8x8 인벤토리 보관 보드">
            {Array.from({ length: BOARD_SLOTS }, (_, index) => {
              const owned = pageItems[index] ?? null;
              const row = Math.floor(index / 8);
              const col = index % 8;
              const isDark = (row + col) % 2 === 1;
              const isSelected = owned !== null && selectedPiece?.id === owned.id;

              return (
                <button
                  key={index}
                  type="button"
                  role="gridcell"
                  disabled={owned === null}
                  data-inventory-slot={index}
                  data-owned-piece-id={owned?.id}
                  aria-selected={isSelected}
                  aria-label={owned ? `${owned.name} (ID ${owned.id})` : `빈 보관 칸 ${index + 1}`}
                  className={[
                    "inventory-board-cell",
                    isDark ? "is-dark" : "is-light",
                    owned ? "has-piece" : "is-empty",
                    isSelected ? "is-selected" : "",
                    owned?.deployed ? "is-deployed" : "",
                  ]
                    .filter(Boolean)
                    .join(" ")}
                  onClick={() => {
                    if (owned) setSelectedPieceId(owned.id);
                  }}
                  onContextMenu={(event) => {
                    if (!owned) return;
                    event.preventDefault();
                    const img =
                      event.currentTarget.querySelector<HTMLElement>(".piece-image") ??
                      event.currentTarget;
                    setInspecting({ owned, sourceRect: img.getBoundingClientRect() });
                  }}
                >
                  {owned && (
                    <>
                      <PieceImage pieceKey={owned.key} owner={0} name={owned.name} />
                      {owned.random_abilities.length > 0 && (
                        <span className="inventory-cell-badge" title="개체별 랜덤 특수능력 보유">
                          ✦
                        </span>
                      )}
                      {owned.deployed && (
                        <span className="inventory-cell-deployed" title="시작 포지션 배치 중">
                          배치
                        </span>
                      )}
                    </>
                  )}
                </button>
              );
            })}
          </div>
        </section>

        <aside className="inventory-detail-panel" aria-label="선택된 기물 정보">
          {selectedPiece ? (
            <>
              <div className="sacrifice-selected-head">
                <div className="sacrifice-selected-art">
                  <PieceImage pieceKey={selectedPiece.key} owner={0} name={selectedPiece.name} />
                </div>
                <div>
                  <h2>{selectedPiece.name}</h2>
                  <p className="clear-reward-score">
                    기물 점수 {selectedPiece.score}점 · 개체 #{selectedPiece.id}
                  </p>
                </div>
              </div>

              <dl className="sacrifice-detail-grid">
                <div>
                  <dt>배치 상태</dt>
                  <dd>
                    {selectedPiece.deployed && selectedDeployedCell !== undefined
                      ? `시작 포지션 ${cellSquareName(selectedDeployedCell).toUpperCase()} 칸에 배치됨`
                      : "미배치 (영구 인벤토리 보관 중)"}
                  </dd>
                </div>
                <div>
                  <dt>행마법</dt>
                  <dd>
                    {selectedSpec?.presentation?.quick_movement ??
                      selectedSpec?.movement ??
                      "행마 정보를 불러올 수 없습니다."}
                  </dd>
                </div>
                <div>
                  <dt>고유 특수능력 및 쿨타임</dt>
                  <dd>
                    {(() => {
                      const actives = (selectedSpec?.abilities ?? []).map((ab) =>
                        (ab.cooldown ?? 0) > 0 ? `${ab.name} (쿨타임 ${ab.cooldown}턴)` : ab.name,
                      );
                      const passives = (selectedSpec?.presentation?.passive_abilities ?? []).map(
                        (ab) => ab.name,
                      );
                      const all = [...actives, ...passives];
                      return all.length > 0 ? all.join(" · ") : "없음";
                    })()}
                  </dd>
                </div>
                <div>
                  <dt>개체별 랜덤 특수능력</dt>
                  <dd>
                    {selectedPiece.random_abilities.length > 0
                      ? selectedPiece.random_abilities
                          .map((ab) => `${ab.icon} ${ab.name} — ${ab.description}`)
                          .join(" / ")
                      : "없음"}
                  </dd>
                </div>
              </dl>

              <div className="clear-reward-actions">
                <button
                  type="button"
                  className="secondary"
                  onClick={(event) => {
                    const panel = event.currentTarget.closest(".inventory-detail-panel");
                    const rect =
                      panel
                        ?.querySelector<HTMLElement>(".sacrifice-selected-art .piece-image")
                        ?.getBoundingClientRect() ?? null;
                    setInspecting({ owned: selectedPiece, sourceRect: rect });
                  }}
                >
                  기물 상세창 열기
                </button>
              </div>
            </>
          ) : (
            <div className="sacrifice-empty-detail">
              <h2>보관 중인 기물이 없습니다</h2>
              <p>
                던전을 클리어해 생존 기물 1기를 영구 인벤토리로 데려오면 체스 보드에 정렬되어 표시됩니다.
              </p>
            </div>
          )}

          <div className="inventory-room-links">
            <button type="button" className="primary" onClick={onOpenSacrifice}>
              제물방으로 이동 →
            </button>
            <button type="button" className="resume-button" onClick={onOpenEnhancement}>
              강화방으로 이동 →
            </button>
          </div>
        </aside>
      </div>

      {inspectedPiece && (
        <PieceInspectionScreen
          key={`inventory-${inspectedPiece.id}`}
          piece={inspectedPiece}
          sourceRect={inspecting?.sourceRect ?? null}
          getSourceRect={getSourceRect}
          compendiumPieces={compendiumPieces}
          encounterStatuses={encounterStatuses}
          onClosed={closeInspection}
        />
      )}
    </main>
  );
}
