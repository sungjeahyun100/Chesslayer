import { useCallback, useMemo, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { PieceImage } from "../PieceImage";
import { PieceInspectionScreen } from "../components/PieceInspectionScreen";
import { buildSyntheticInspectPiece } from "../expedition/expeditionView";
import type { StatusCatalogEntry } from "../game/statusCatalog";
import type { OwnedPieceView, ProfileSnapshot } from "../types";

export function EnhancementRoomScreen({
  snapshot,
  compendiumPieces,
  encounterStatuses,
  onOpenSacrifice,
  onBack,
}: {
  snapshot: ProfileSnapshot | null;
  compendiumPieces: CompendiumPiece[];
  encounterStatuses: StatusCatalogEntry[];
  onOpenSacrifice: () => void;
  onBack: () => void;
}) {
  const [selectedPieceId, setSelectedPieceId] = useState<number | null>(null);
  const [inspecting, setInspecting] = useState<{
    owned: OwnedPieceView;
    sourceRect: DOMRect | null;
  } | null>(null);

  const inventory = snapshot?.inventory ?? [];
  const enhancementEnabled = snapshot?.enhancement_enabled ?? false;

  const compendiumByKind = useMemo(
    () => new Map(compendiumPieces.map((entry) => [entry.kind, entry])),
    [compendiumPieces],
  );

  const selectedPiece: OwnedPieceView | null = useMemo(
    () => inventory.find((piece) => piece.id === selectedPieceId) ?? null,
    [inventory, selectedPieceId],
  );

  const inspectedPiece = useMemo(() => {
    if (!inspecting) return null;
    const spec = compendiumByKind.get(inspecting.owned.kind);
    return buildSyntheticInspectPiece({
      id: 880000 + inspecting.owned.id,
      kind: inspecting.owned.kind,
      key: inspecting.owned.key,
      name: inspecting.owned.name,
      description: spec?.description ?? "",
      square: inspecting.owned.deployed ? "시작 포지션 배치됨" : "영구 인벤토리",
      spec,
      randomAbilities: inspecting.owned.random_abilities,
    });
  }, [compendiumByKind, inspecting]);

  const closeInspection = useCallback(() => setInspecting(null), []);
  const getSourceRect = useCallback(() => inspecting?.sourceRect ?? null, [inspecting]);

  return (
    <main className="enhancement-room-screen" aria-label="강화방">
      <header className="main-hub-header">
        <div className="main-hub-title">
          <p className="eyebrow">CHESSLAYER · ENHANCEMENT ROOM</p>
          <h1>강화방</h1>
          <p className="main-hub-subtitle">
            영구 인벤토리에 보관된 기물의 영구 성장을 관리할 수 있는 공간입니다.
          </p>
        </div>

        <div className="main-hub-controls">
          <button type="button" className="resume-button" onClick={onOpenSacrifice}>
            제물방 이동
          </button>
          <button type="button" className="resume-button" onClick={onBack}>
            ← 메인 허브로 돌아가기
          </button>
        </div>
      </header>

      <section className="enhancement-policy-banner" role="status" aria-live="polite">
        <div>
          <strong>영구 강화 규칙 준비 중</strong>
          <p>
            현재 버전에서는 강화방 진입 경로와 확장 지점만 연결되어 있습니다. 강화 방식, 필요 자원,
            강화 단계 및 기존 테크트리·랜덤 특수능력·원정 강화와의 연계 규칙은 기획 확정 후 적용됩니다.
          </p>
        </div>
        <span className="enhancement-status-pill">
          {enhancementEnabled ? "활성화됨" : "규칙 확정 대기"}
        </span>
      </section>

      <div className="sacrifice-layout">
        <section className="sacrifice-list-panel" aria-label="보유 기물 목록">
          <div className="sacrifice-panel-head">
            <h2>영구 인벤토리 기물</h2>
            <span>{inventory.length}기 보관 중</span>
          </div>

          {inventory.length === 0 ? (
            <p className="outcome-reward-empty">
              영구 인벤토리에 보관 중인 기물이 없습니다.
            </p>
          ) : (
            <div className="sacrifice-piece-list" role="radiogroup" aria-label="강화방 기물 목록">
              {inventory.map((owned) => {
                const isSelected = selectedPiece?.id === owned.id;
                return (
                  <button
                    key={owned.id}
                    type="button"
                    role="radio"
                    aria-checked={isSelected}
                    className={`sacrifice-piece-row${isSelected ? " is-selected" : ""}`}
                    onClick={() => setSelectedPieceId(owned.id)}
                  >
                    <span className="hub-inventory-thumb">
                      <PieceImage pieceKey={owned.key} owner={0} name={owned.name} />
                    </span>
                    <span className="sacrifice-piece-info">
                      <strong>{owned.name}</strong>
                      <small>
                        점수 {owned.score}점
                        {owned.deployed ? " · 시작 포지션 배치 중" : " · 보관 중"}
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
        </section>

        <section className="sacrifice-detail-panel" aria-label="기물 정보 및 확장 상태">
          {selectedPiece ? (
            <>
              <div className="sacrifice-selected-head">
                <div className="sacrifice-selected-art">
                  <PieceImage pieceKey={selectedPiece.key} owner={0} name={selectedPiece.name} />
                </div>
                <div>
                  <h2>{selectedPiece.name}</h2>
                  <p className="clear-reward-score">기물 점수 {selectedPiece.score}점</p>
                </div>
              </div>

              <dl className="sacrifice-detail-grid">
                <div>
                  <dt>개체별 랜덤 특수능력</dt>
                  <dd>
                    {selectedPiece.random_abilities.length > 0
                      ? selectedPiece.random_abilities
                          .map((ab) => `${ab.icon} ${ab.name} (${ab.description})`)
                          .join(" · ")
                      : "없음"}
                  </dd>
                </div>
                <div>
                  <dt>영구 강화 상태</dt>
                  <dd>미적용 (향후 영구 강화 슬롯 `permanent_enhancement` 연동 예정)</dd>
                </div>
              </dl>

              <div className="clear-reward-actions">
                <button
                  type="button"
                  className="secondary"
                  onClick={(event) => {
                    const panel = event.currentTarget.closest(".sacrifice-detail-panel");
                    const rect =
                      panel?.querySelector<HTMLElement>(".sacrifice-selected-art .piece-image")
                        ?.getBoundingClientRect() ?? null;
                    setInspecting({ owned: selectedPiece, sourceRect: rect });
                  }}
                >
                  기물 상세 정보 보기
                </button>
              </div>
            </>
          ) : (
            <div className="sacrifice-empty-detail">
              <h2>보유 기물을 선택하세요</h2>
              <p>
                영구 인벤토리 기물을 선택해 기본 정보, 랜덤 특수능력 및 상세 행마법을 미리 확인할 수 있습니다.
              </p>
            </div>
          )}
        </section>
      </div>

      {inspectedPiece && (
        <PieceInspectionScreen
          key={`enhancement-${inspectedPiece.id}`}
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
