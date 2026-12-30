import { useEffect, useMemo, useRef, useState, type CSSProperties, type RefObject } from "react";
import type { CompendiumPiece } from "../Compendium";
import { PieceImage } from "../PieceImage";
import { CodexUpgradeTreeModal } from "./CodexUpgradeTree";
import { ManaIcon } from "./ManaIcon";
import { MovementMiniBoard } from "./MovementVisualizer";
import { randomAbilityCategoryLabels } from "./pieceInfo";
import type {
  AbilityDisplayMeta,
  BattleDetailExtras,
  CodexDetailExtras,
  UnitDetailViewModel,
} from "./unitDetailTypes";

type BoardViewMode = "active" | "base" | "shots" | `absorbed:${number}`;

export interface UnitDetailViewerProps {
  viewModel: UnitDetailViewModel;
  pieceKey: string;
  owner: 0 | 1;
  activeBoardPiece: CompendiumPiece | null;
  baseBoardPiece: CompendiumPiece | null;
  abilityMetaById?: Record<string, AbilityDisplayMeta>;
  battleExtras?: BattleDetailExtras;
  codexExtras?: CodexDetailExtras;
  heroWrapRef?: RefObject<HTMLDivElement | null>;
  onToggleTier?: () => void;
  onSelectKeyword?: (keyword: string) => void;
  onSelectSynergy?: (id: string) => void;
}

function tierBadgeLabel(viewModel: UnitDetailViewModel, battleExtras?: BattleDetailExtras): string | null {
  if (viewModel.mode === "battle") {
    return battleExtras?.upgradeTierLabel ?? null;
  }
  if (!viewModel.unlocked) return "미발견";
  if (viewModel.tier === "upgraded") return "강화 단계";
  if (viewModel.tier === "special") return "특수 개체";
  return "기본 단계";
}

export function UnitDetailViewer({
  viewModel,
  pieceKey,
  owner,
  activeBoardPiece,
  baseBoardPiece,
  abilityMetaById = {},
  battleExtras,
  codexExtras,
  heroWrapRef,
  onToggleTier,
  onSelectKeyword,
  onSelectSynergy,
}: UnitDetailViewerProps) {
  const [boardView, setBoardView] = useState<BoardViewMode>("active");
  const [activeKeywordKey, setActiveKeywordKey] = useState<string | null>(null);
  const [isTreeModalOpen, setIsTreeModalOpen] = useState(false);
  const codexHeadingRef = useRef<HTMLHeadingElement>(null);
  const treeTriggerRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    setBoardView("active");
    setActiveKeywordKey(null);
    setIsTreeModalOpen(false);
  }, [viewModel.id, viewModel.tier]);

  const resolvedBoardPiece: CompendiumPiece | null = useMemo(() => {
    if (boardView === "shots") {
      return baseBoardPiece;
    }
    if (boardView === "base") {
      return baseBoardPiece;
    }
    if (boardView.startsWith("absorbed:") && battleExtras) {
      const idx = Number(boardView.slice("absorbed:".length));
      return battleExtras.absorbedPieces[idx]?.piece ?? null;
    }
    return activeBoardPiece;
  }, [boardView, activeBoardPiece, baseBoardPiece, battleExtras]);

  const hasShots = (baseBoardPiece?.shots.length ?? 0) > 0;
  const hasOverride = Boolean(battleExtras?.diceLabel);
  const hasAbsorbed = Boolean(battleExtras?.absorbedPieces.some((item) => item.piece !== null));
  const showBoardTabs = hasShots || hasOverride || hasAbsorbed;

  const isCodex = viewModel.mode === "codex";
  const isLocked = isCodex && !viewModel.unlocked;
  const factionLabel =
    viewModel.faction === "ally" ? "아군" : viewModel.faction === "enemy" ? "적군" : "중립";
  const canToggleTier =
    isCodex &&
    !isLocked &&
    Boolean(viewModel.availableTiers && viewModel.availableTiers.includes("base") && viewModel.availableTiers.includes("upgraded")) &&
    Boolean(onToggleTier);
  const staticTierLabel = tierBadgeLabel(viewModel, battleExtras);
  const showMoveMana = isCodex ? Boolean(codexExtras?.hasManaCost) : Boolean(battleExtras?.showMoveManaCost);

  return (
    <div className="inspection-stage">
      {/* Left 40% — Piece Showcase */}
      <section className="inspection-showcase" aria-label="기물 정보 요약">
        <div className="inspection-telemetry" onClick={(event) => event.stopPropagation()}>
          <span className={`inspection-pill faction-${viewModel.faction}`}>{factionLabel}</span>
          {isCodex ? (
            <span className="inspection-pill coord" data-testid="codex-number">
              {viewModel.codexNo}
            </span>
          ) : (
            viewModel.battleContext && (
              <span className="inspection-pill coord">
                {battleExtras?.inSubspace
                  ? `아공간 · ${viewModel.battleContext.coord}`
                  : viewModel.battleContext.coord}
              </span>
            )
          )}
          {!isCodex && battleExtras?.royal && <span className="inspection-pill royal">★ 로얄</span>}
          {canToggleTier ? (
            <button
              type="button"
              className="inspection-pill tier-toggle"
              data-testid="codex-tier-toggle"
              aria-pressed={viewModel.tier === "upgraded"}
              onClick={onToggleTier}
              title="Tab 키 또는 클릭으로 기본/강화 단계 전환"
            >
              <span className={viewModel.tier === "base" ? "tier-active" : ""}>기본</span>
              <span aria-hidden="true">↔</span>
              <span className={viewModel.tier === "upgraded" ? "tier-active" : ""}>강화</span>
            </button>
          ) : (
            staticTierLabel && (
              <span className={`inspection-pill tier${isLocked ? " locked" : ""}`}>{staticTierLabel}</span>
            )
          )}
        </div>

        <div key={isCodex ? `piece-${viewModel.id}` : undefined} className="inspection-pedestal" aria-hidden="true">
          <div className="inspection-spotlight" />
          <div className="inspection-reticle" />
          <div className="inspection-floor-shadow" />
          <div
            className={`inspection-hero-piece${isLocked ? " is-locked-silhouette" : ""}`}
            ref={heroWrapRef}
          >
            <PieceImage
              pieceKey={pieceKey}
              owner={owner}
              name={isLocked ? "" : viewModel.name}
            />
          </div>
        </div>

        <div
          key={isCodex ? `identity-${viewModel.id}` : undefined}
          className="inspection-identity"
          onClick={(event) => event.stopPropagation()}
        >
          {isLocked ? (
            <>
              <p className="inspection-eyebrow">미발견 개체 · {viewModel.codexNo}</p>
              <h2>???</h2>
              <p className="inspection-locked-summary">아직 조우하거나 해금하지 않은 기물입니다.</p>
            </>
          ) : (
            <>
              <p className="inspection-eyebrow">
                {viewModel.categoryLabel}
                {!isCodex && typeof battleExtras?.score === "number" ? ` · 기물점수 ${battleExtras.score}` : ""}
                {!isCodex && battleExtras?.baseName ? ` · 원형 ${battleExtras.baseName}` : ""}
              </p>
              <h2 ref={isCodex ? codexHeadingRef : undefined} tabIndex={isCodex ? -1 : undefined}>
                {viewModel.name}
              </h2>

              {(battleExtras?.stats ||
                battleExtras?.bossStats ||
                codexExtras?.startingStats ||
                showMoveMana) && (
                <div className="inspection-stat-row">
                  {!isCodex && battleExtras?.stats && (
                    <>
                      <div className="inspection-stat">
                        <span>체력</span>
                        <strong>
                          {battleExtras.stats.health}
                          <small>/{battleExtras.stats.max_health}</small>
                        </strong>
                      </div>
                      <div className="inspection-stat">
                        <span>공격력</span>
                        <strong>{battleExtras.stats.attack}</strong>
                      </div>
                    </>
                  )}
                  {isCodex && codexExtras?.startingStats && (
                    <>
                      <div className="inspection-stat">
                        <span>기본 체력</span>
                        <strong>{codexExtras.startingStats[0]}</strong>
                      </div>
                      <div className="inspection-stat">
                        <span>기본 공격력</span>
                        <strong>{codexExtras.startingStats[1]}</strong>
                      </div>
                    </>
                  )}
                  {showMoveMana && (
                    <div
                      className={`inspection-stat mana${!isCodex && battleExtras?.moveManaForRecruit ? " recruit" : ""}`}
                      data-testid="inspection-move-mana"
                    >
                      <span>
                        {!isCodex && battleExtras?.moveManaForRecruit ? "영입 시 행마 마나" : "행마 마나"}
                      </span>
                      <strong aria-label={`행마당 마나 ${viewModel.manaCost}`}>
                        <ManaIcon className="inspection-mana-icon" />
                        {viewModel.manaCost}
                      </strong>
                    </div>
                  )}
                  {!isCodex && battleExtras?.bossStats && (
                    <>
                      <div className="inspection-stat boss">
                        <span>보스 HP</span>
                        <strong>{battleExtras.bossStats.hp}</strong>
                      </div>
                      <div className="inspection-stat boss">
                        <span>샷건</span>
                        <strong>
                          {battleExtras.bossStats.ammo}
                          <small>/{battleExtras.bossStats.maxAmmo}</small>
                        </strong>
                      </div>
                    </>
                  )}
                </div>
              )}

              {!isCodex && battleExtras?.moveManaForRecruit && (
                <p className="inspection-mana-note">
                  영입하여 아군으로 사용할 때 행마당 마나 {viewModel.manaCost} 소비
                </p>
              )}
              {!isCodex && battleExtras?.bossStats?.hookName && (
                <p className="inspection-boss-hook">
                  갈고리 지정: {battleExtras.bossStats.hookName} (자신의 다음 턴에 끌어옴)
                </p>
              )}
            </>
          )}

          <p className="inspection-dismiss-hint">
            {isCodex ? "↑↓ 기물 이동 · Tab 단계 전환 · ESC 닫기" : "ESC · 우클릭 · 배경 클릭으로 복귀"}
          </p>
        </div>
      </section>

      {/* Right 60% — Tactical Intel */}
      <section
        key={isCodex ? viewModel.id : undefined}
        className="inspection-intel"
        aria-label="전술 상세 분석"
        onClick={(event) => event.stopPropagation()}
      >
        {isLocked ? (
          <div className="inspection-section codex-locked-panel" style={{ "--stagger": "50ms" } as CSSProperties}>
            <div className="inspection-section-head">
              <h3 ref={codexHeadingRef} tabIndex={-1}>해금 · 조우 조건</h3>
              <span className="inspection-section-count">미발견</span>
            </div>
            <div className="codex-locked-card">
              <span className="codex-lock-emblem" aria-hidden="true">
                🔒
              </span>
              <div className="codex-locked-copy">
                <strong>해금 및 조우 조건</strong>
                <p>{viewModel.codexMeta?.unlockCondition ?? "원정 또는 기물 강화를 통해 발견할 수 있습니다."}</p>
                <span className="codex-locked-sub">
                  기물을 발견하면 행마법과 특수능력이 도감에 기록됩니다.
                </span>
              </div>
            </div>
          </div>
        ) : (
          <>
            {/* 1. 행마법 */}
            <div className="inspection-section" style={{ "--stagger": "50ms" } as CSSProperties}>
              <div className="inspection-section-head">
                <h3>행마법</h3>
                <span className="inspection-section-sub">{viewModel.movement.summary}</span>
              </div>

              {showBoardTabs && (
                <div className="inspection-mode-tabs" role="tablist" aria-label="행마 시각화 전환">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={boardView === "active"}
                    className={boardView === "active" ? "selected" : ""}
                    onClick={() => setBoardView("active")}
                  >
                    {hasOverride ? "현재 행마" : "기본 행마"}
                  </button>
                  {hasOverride && (
                    <button
                      type="button"
                      role="tab"
                      aria-selected={boardView === "base"}
                      className={boardView === "base" ? "selected" : ""}
                      onClick={() => setBoardView("base")}
                    >
                      고유 행마
                    </button>
                  )}
                  {hasShots && (
                    <button
                      type="button"
                      role="tab"
                      aria-selected={boardView === "shots"}
                      className={boardView === "shots" ? "selected" : ""}
                      onClick={() => setBoardView("shots")}
                    >
                      사격 범위
                    </button>
                  )}
                  {battleExtras?.absorbedPieces.map((absorbed, idx) =>
                    absorbed.piece ? (
                      <button
                        key={`absorbed-${absorbed.name}-${idx}`}
                        type="button"
                        role="tab"
                        aria-selected={boardView === `absorbed:${idx}`}
                        className={boardView === `absorbed:${idx}` ? "selected" : ""}
                        onClick={() => setBoardView(`absorbed:${idx}`)}
                      >
                        흡수 · {absorbed.name}
                      </button>
                    ) : null,
                  )}
                </div>
              )}

              <div className="inspection-movement-grid">
                {resolvedBoardPiece ? (
                  <MovementMiniBoard
                    piece={resolvedBoardPiece}
                    mode={boardView === "shots" ? "shots" : "movement"}
                    owner={owner}
                    variant="tactical"
                    interactiveOrigin={isCodex}
                  />
                ) : (
                  <p className="inspection-empty">
                    {battleExtras?.hatchLocked ? "이동 불가" : "행마 격자 데이터를 불러올 수 없습니다."}
                  </p>
                )}

                <div className="inspection-movement-notes">
                  {battleExtras?.auxiliaryNote && (
                    <p className="inspection-aux-note">{battleExtras.auxiliaryNote}</p>
                  )}
                  {battleExtras && battleExtras.absorbedPieces.length > 0 && (
                    <p className="inspection-absorbed-note">
                      흡수한 행마: {battleExtras.absorbedPieces.map((item) => item.name).join(", ")}
                    </p>
                  )}
                  <p className="inspection-rule-disclaimer">{viewModel.movement.footnote}</p>
                </div>
              </div>
            </div>

            {/* 2. 특수능력 */}
            <div className="inspection-section" style={{ "--stagger": "110ms" } as CSSProperties}>
              <div className="inspection-section-head">
                <h3>특수능력</h3>
                <span className="inspection-section-count">
                  {viewModel.abilities.length > 0 ? `${viewModel.abilities.length}개` : "없음"}
                </span>
              </div>

              {viewModel.abilities.length > 0 ? (
                <ul className="inspection-list">
                  {viewModel.abilities.map((ability) => {
                    const meta = abilityMetaById[ability.id];
                    const kind = meta?.kind ?? "passive";
                    return (
                      <li key={ability.id} className={`inspection-item ability-${kind}`}>
                        <span className="inspection-item-icon" aria-hidden="true">
                          {meta?.icon ?? "✦"}
                        </span>
                        <div className="inspection-item-body">
                          <div className="inspection-item-title">
                            <strong>{ability.name}</strong>
                            <span className={`kind-tag ${kind}`}>
                              {kind === "active" ? "능동" : "패시브"}
                            </span>
                            {meta?.condition && <span className="meta-tag">{meta.condition}</span>}
                            {meta?.availability && <span className="meta-tag live">{meta.availability}</span>}
                            {ability.statusBadges?.map((badge, badgeIdx) => (
                              <span
                                key={`${ability.id}-badge-${badgeIdx}`}
                                className={`codex-status-badge ${badge.type}`}
                              >
                                {badge.type === "inflict" ? `부여: ${badge.label}` : `면역: ${badge.label}`}
                              </span>
                            ))}
                          </div>
                          {kind === "active" && (
                            <div className="ability-cost-row" aria-label="능력 소비 및 쿨타임">
                              <span className="ability-cost-pill mana">
                                <ManaIcon className="ability-mana-icon" />
                                <span>능력 마나</span>
                                <strong>{meta?.manaCost ?? 0}</strong>
                              </span>
                              <span className="ability-cost-pill cooldown">
                                <span>쿨타임</span>
                                <strong>
                                  {meta?.cooldownTurns && meta.cooldownTurns > 0
                                    ? `${meta.cooldownTurns}턴`
                                    : "없음"}
                                </strong>
                              </span>
                              {meta?.remainingCooldown && meta.remainingCooldown > 0 ? (
                                <span className="ability-cost-pill cooldown-remaining">
                                  <span>남은 쿨타임</span>
                                  <strong>{meta.remainingCooldown}턴</strong>
                                </span>
                              ) : null}
                            </div>
                          )}
                          <p>{ability.desc}</p>
                          {isCodex && ability.keywords.length > 0 && (
                            <div className="codex-keyword-row" aria-label="관련 키워드">
                              {ability.keywords.map((keyword) => {
                                const chipKey = `${ability.id}:${keyword}`;
                                const info = codexExtras?.keywordDescriptions[keyword];
                                const isOpen = activeKeywordKey === chipKey;
                                return (
                                  <span
                                    key={chipKey}
                                    className="codex-keyword-wrap"
                                    onMouseEnter={() => setActiveKeywordKey(chipKey)}
                                    onMouseLeave={() =>
                                      setActiveKeywordKey((cur) => (cur === chipKey ? null : cur))
                                    }
                                  >
                                    <button
                                      type="button"
                                      className={`codex-keyword-chip${isOpen ? " active" : ""}`}
                                      onFocus={() => setActiveKeywordKey(chipKey)}
                                      onBlur={() =>
                                        setActiveKeywordKey((cur) => (cur === chipKey ? null : cur))
                                      }
                                      onClick={() => {
                                        if (info?.targetTab && onSelectKeyword) {
                                          onSelectKeyword(keyword);
                                        } else {
                                          setActiveKeywordKey((cur) => (cur === chipKey ? null : chipKey));
                                        }
                                      }}
                                    >
                                      #{keyword}
                                    </button>
                                    {isOpen && info && (
                                      <span className="codex-keyword-popover" role="tooltip">
                                        <strong>{info.title}</strong>
                                        <span>{info.summary}</span>
                                        {info.targetTab && <small>클릭하여 도감에서 보기</small>}
                                      </span>
                                    )}
                                  </span>
                                );
                              })}
                            </div>
                          )}
                        </div>
                      </li>
                    );
                  })}
                </ul>
              ) : (
                <p className="inspection-empty">고유 특수능력 없음</p>
              )}
            </div>

            {!isCodex && battleExtras && battleExtras.randomAbilities.length > 0 && (
              <div className="inspection-section" style={{ "--stagger": "140ms" } as CSSProperties}>
                <div className="inspection-section-head">
                  <h3>개체별 랜덤 특수능력</h3>
                  <span className="inspection-section-count">
                    {battleExtras.randomAbilities.length}개
                  </span>
                </div>
                <ul className="inspection-list">
                  {battleExtras.randomAbilities.map((ability) => (
                    <li
                      key={`random:${ability.id}`}
                      className="inspection-item ability-passive"
                      data-random-ability={ability.key}
                    >
                      <span className="inspection-item-icon" aria-hidden="true">
                        {ability.icon}
                      </span>
                      <div className="inspection-item-body">
                        <div className="inspection-item-title">
                          <strong>{ability.name}</strong>
                          <span className="meta-tag permanent">{randomAbilityCategoryLabels[ability.category]}</span>
                        </div>
                        <p>{ability.description}</p>
                      </div>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {/* 3. Battle: 상태이상 | Codex: 연계 · 해금 */}
            {!isCodex ? (
              <div className="inspection-section" style={{ "--stagger": "165ms" } as CSSProperties}>
                <div className="inspection-section-head">
                  <h3>상태이상</h3>
                  <span className="inspection-section-count">
                    {battleExtras && battleExtras.statuses.length > 0
                      ? `${battleExtras.statuses.length}개 적용`
                      : "없음"}
                  </span>
                </div>

                {battleExtras && battleExtras.statuses.length > 0 ? (
                  <ul className="inspection-list">
                    {battleExtras.statuses.map((status) => (
                      <li
                        key={status.id}
                        className={`inspection-item status-item${status.harmful ? " harmful" : ""}`}
                      >
                        <span className="inspection-item-icon status-badge" aria-hidden="true">
                          {status.icon}
                        </span>
                        <div className="inspection-item-body">
                          <div className="inspection-item-title">
                            <strong>{status.name}</strong>
                            {status.stackLabel && <span className="meta-tag stack">{status.stackLabel}</span>}
                            {status.remaining && <span className="meta-tag">{status.remaining}</span>}
                            {status.permanent && <span className="meta-tag permanent">전투 중 영구</span>}
                          </div>
                          <p>{status.description}</p>
                        </div>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="inspection-empty">적용된 상태이상 없음</p>
                )}
              </div>
            ) : (
              <div className="inspection-section" style={{ "--stagger": "165ms" } as CSSProperties}>
                <div className="inspection-section-head">
                  <h3>연계 · 해금</h3>
                  <span className="inspection-section-count">
                    {codexExtras?.upgradeTree || codexExtras?.synergyItems.length
                      ? "경로 및 연계"
                      : "기본 정보"}
                  </span>
                </div>

                <div className="codex-relation-grid">
                  <div className="codex-relation-block">
                    <h4 className="codex-relation-label">승급 · 진화 경로</h4>
                    {codexExtras?.upgradeTree ? (
                      <div className="codex-tree-trigger-row">
                        <button
                          ref={treeTriggerRef}
                          type="button"
                          className="codex-tree-open-btn"
                          data-testid="codex-open-tree"
                          onClick={() => setIsTreeModalOpen(true)}
                        >
                          트리 보기
                        </button>
                      </div>
                    ) : (
                      <p className="inspection-empty">별도의 영구 강화 경로가 없습니다.</p>
                    )}
                  </div>

                  {codexExtras && codexExtras.synergyItems.length > 0 && (
                    <div className="codex-relation-block codex-synergy-block">
                      <h4 className="codex-relation-label">연계 · 관련 기물</h4>
                      <div className="codex-synergy-chips">
                        {codexExtras.synergyItems.map((item) => (
                          <button
                            key={item.id}
                            type="button"
                            className="codex-relation-chip"
                            onClick={() => onSelectSynergy?.(item.id)}
                          >
                            <span className="codex-rel-dir">{item.relationLabel}</span>
                            <strong>{item.unlocked ? `${item.codexNo} ${item.name}` : `${item.codexNo} ???`}</strong>
                          </button>
                        ))}
                      </div>
                    </div>
                  )}

                  <div className="codex-relation-block">
                    <span className="codex-relation-label">해금 · 조우 조건</span>
                    <p className="codex-unlock-text">
                      {viewModel.codexMeta?.unlockCondition ?? "기본 해금 기물"}
                    </p>
                  </div>

                  {viewModel.codexMeta?.lore && (
                    <details className="codex-lore-disclosure">
                      <summary>배경 설정</summary>
                      <p>{viewModel.codexMeta.lore}</p>
                    </details>
                  )}
                </div>
              </div>
            )}
          </>
        )}
      </section>

      {isCodex && !isLocked && isTreeModalOpen && codexExtras?.upgradeTree && (
        <CodexUpgradeTreeModal
          data={codexExtras.upgradeTree}
          faction={viewModel.faction}
          onClose={() => {
            setIsTreeModalOpen(false);
            window.requestAnimationFrame(() => treeTriggerRef.current?.focus());
          }}
          onSelect={(id) => {
            setIsTreeModalOpen(false);
            onSelectSynergy?.(id);
            window.requestAnimationFrame(() => codexHeadingRef.current?.focus());
          }}
        />
      )}
    </div>
  );
}
