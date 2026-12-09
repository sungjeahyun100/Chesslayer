import { useEffect, useState } from "react";
import type { CompendiumPiece } from "../Compendium";
import { ItemIcon } from "../ContentArt";
import { PieceImage } from "../PieceImage";
import { UpgradeTree } from "../UpgradeTree";
import type { Command, Snapshot } from "../types";
import { getHeroGrowthView, HERO_ITEM_FALLBACK_NAMES, HERO_ITEM_IDS } from "./heroView";

const {
  imperfectEvolution,
  perfectEvolution,
  philosophers,
  imperfectExtraction,
  extraction,
} = HERO_ITEM_IDS;

const ALL_STONES = [
  imperfectEvolution,
  perfectEvolution,
  philosophers,
  imperfectExtraction,
  extraction,
] as const;

type EvolutionCost = { stone: "imperfect" | "perfect"; count: number };
type ActionFeedback = {
  action: "evolve" | "convert" | "extract";
  logStart: number;
  pieceId?: number;
  expectedKind?: number;
};

function pieceAbilities(spec?: CompendiumPiece): string[] {
  if (!spec) return [];
  return [
    ...(spec.abilities ?? []).map((entry) => entry.name),
    ...(spec.presentation?.passive_abilities ?? []).map((entry) => entry.name),
  ];
}

export function HeroGrowthPanel({ state, send, compendiumPieces = [], onBackToHub }: {
  state: Snapshot;
  send: (command: Command) => boolean;
  compendiumPieces?: CompendiumPiece[];
  onBackToHub: () => void;
}) {
  const [pieceId, setPieceId] = useState<number>();
  const [extractPieceId, setExtractPieceId] = useState<number>();
  const [selection, setSelection] = useState<{ from: number; to: number }>();
  const [cost, setCost] = useState<EvolutionCost>();
  const [feedback, setFeedback] = useState<ActionFeedback | null>(null);

  const growth = getHeroGrowthView(state);
  const alive = state.rest_options.filter((piece) => !piece.dead);
  const current = alive.find((piece) => piece.id === pieceId) ?? alive[0];
  useEffect(() => { setSelection(undefined); }, [current?.id, current?.kind]);

  if (!growth) return null;
  const canUseStones = state.phase === "rest";
  const target = selection?.from === current?.kind ? selection?.to : undefined;
  const paths = state.upgrade_paths.filter((path) => path.from === current?.kind);
  const next = paths.find((path) => path.to === target);
  const selectedPath = state.upgrade_paths.find((path) => path.to === target);
  const currentExtraction = growth.extractions.find((entry) => entry.piece_id === current?.id);

  const extractions = growth.extractions;
  const selectedExtraction = extractions.find((entry) => entry.piece_id === extractPieceId)
    ?? currentExtraction
    ?? extractions[0];
  const selectedExtractPiece = selectedExtraction
    ? alive.find((piece) => piece.id === selectedExtraction.piece_id)
    : undefined;

  const held = (id: string) => state.inventory.find((item) => item.id === id);
  const itemName = (id: string) => held(id)?.name ?? HERO_ITEM_FALLBACK_NAMES[id] ?? id;
  const quantity = (id: string) => held(id)?.quantity ?? 0;

  const imperfectQuantity = quantity(imperfectEvolution);
  const philosophersQuantity = quantity(philosophers);
  const { conversion_cost: conversionCost, conversion_output: conversionOutput } = growth;

  const costs = growth.evolution_costs.map((option) => ({
    ...option,
    quantity: quantity(option.item_id),
  }));
  const selectedCost = costs.find((option) => option.stone === cost?.stone && option.count === cost.count);
  const canPay = selectedCost !== undefined && selectedCost.quantity >= selectedCost.count;

  const currentSpec = current
    ? compendiumPieces.find((piece) => piece.kind === current.kind)
    : undefined;
  const nextSpec = next
    ? compendiumPieces.find((piece) => piece.kind === next.to)
    : undefined;
  const currentLevel = current?.upgrades.length ?? 0;

  function runAction(command: Command, nextFeedback: Omit<ActionFeedback, "logStart">) {
    const logStart = state.log.length;
    if (send(command)) {
      setFeedback({ ...nextFeedback, logStart });
    }
  }

  const newLogs = feedback ? state.log.slice(feedback.logStart) : [];
  const primaryResultLine = feedback?.action === "extract"
    ? (newLogs.find((line) => line.includes("경험 추출")) ?? newLogs[0] ?? state.log.at(-1))
    : feedback?.action === "convert"
      ? `${itemName(philosophers)} 변환 완료 · ${itemName(perfectEvolution)} ${conversionOutput}개 획득`
      : (newLogs.at(-1) ?? state.log.at(-1));
  const isFailure = Boolean(
    feedback?.action === "evolve"
    && feedback.pieceId !== undefined
    && feedback.expectedKind !== undefined
    && state.rest_options.find((piece) => piece.id === feedback.pieceId)?.kind !== feedback.expectedKind,
  );
  const resultKind = !feedback ? undefined : isFailure ? "failure" : "success";

  const canConvert = canUseStones && Boolean(held(philosophers)?.usable);
  const canExtractWith = (id: string) => Boolean(
    canUseStones
    && selectedExtraction
    && held(id)?.targets.some((entry) => entry.type === "piece" && entry.id === selectedExtraction.piece_id),
  );

  return (
    <section className="hero-enhance-space" aria-labelledby="hero-enhance-title">
      <div className="hero-rest-header">
        <div>
          <span className="section-label">휴식 · 기물 강화</span>
          <h2 id="hero-enhance-title">전용 강화 공간</h2>
          <p className="hero-rest-subtitle">
            보유한 강화석을 원하는 만큼 연속으로 사용할 수 있습니다. 강화 완료 후 허브로 돌아가세요.
          </p>
        </div>
        <div className="hero-rest-header-actions">
          <button type="button" className="primary" onClick={onBackToHub}>
            강화 완료 / 허브로 돌아가기
          </button>
        </div>
      </div>

      {!canUseStones && (
        <p className="hero-growth-phase-warning" role="alert">
          휴식 공간에서만 강화석과 추출석을 사용할 수 있습니다.
        </p>
      )}

      <section className="hero-stone-summary" aria-label="보유 강화석 현황">
        {ALL_STONES.map((id) => (
          <div key={id} className="hero-stone-chip" data-item-id={id} title={held(id)?.description ?? itemName(id)}>
            <ItemIcon image={id} />
            <span>{itemName(id)}</span>
            <strong>{quantity(id)}개</strong>
          </div>
        ))}
      </section>

      {feedback && primaryResultLine && (
        <p className="hero-growth-result" data-result={resultKind} role="status">
          <strong>{isFailure ? "강화 실패" : feedback.action === "evolve" ? "강화 성공" : feedback.action === "extract" ? "추출 완료" : "변환 완료"}</strong>
          <span>{primaryResultLine}</span>
        </p>
      )}

      <section className="hero-growth-section hero-growth-evolution" aria-labelledby="hero-evolution-title">
        <h3 id="hero-evolution-title">진화석 강화</h3>
        <div className="hero-enhance-roster" role="group" aria-label="강화 대상 기물">
          {state.rest_options.map((piece) => {
            const isSelected = current?.id === piece.id;
            return (
              <button
                key={piece.id}
                type="button"
                className={`hero-enhance-piece ${piece.dead ? "is-dead" : ""} ${isSelected ? "is-selected" : ""}`}
                data-piece-id={piece.id}
                data-dead={piece.dead ? "true" : undefined}
                disabled={piece.dead}
                aria-pressed={isSelected}
                onClick={() => !piece.dead && setPieceId(piece.id)}
              >
                <PieceImage pieceKey={piece.key} name={piece.name} />
                <div>
                  <strong>{piece.name}</strong>
                  <small>
                    {piece.square}
                    {piece.dead
                      ? " · 전사 · 강화 불가"
                      : piece.upgrades.length > 0
                        ? ` · ${piece.upgrades.length}강`
                        : ""}
                  </small>
                </div>
              </button>
            );
          })}
        </div>

        {current ? (
          <>
            {state.upgrade_paths.some((path) => path.from === current.kind || path.to === current.kind) ? (
              <UpgradeTree
                key={`${current.id}:${current.kind}`}
                piece={{ ...current, can_upgrade: paths.some((path) => path.unlocked) }}
                paths={state.upgrade_paths}
                acquired={currentExtraction?.acquired ?? []}
                selectedKind={target}
                onSelect={(to) => setSelection(to === undefined ? undefined : { from: current.kind, to })}
                completed={false}
                inlineConfirm
              />
            ) : (
              <p className="hero-growth-empty">이 기물의 강화 경로가 없습니다.</p>
            )}

            {paths.length > 0 && (
              <div className="hero-growth-branches" role="group" aria-label="다음 강화 단계 선택">
                {paths.map((path) => (
                  <button
                    key={path.to}
                    type="button"
                    className={`hero-branch-choice ${target === path.to ? "is-selected" : ""}`}
                    aria-pressed={target === path.to}
                    onClick={() => setSelection({ from: current.kind, to: path.to })}
                  >
                    <PieceImage pieceKey={path.to_key} name={path.to_name} />
                    <span>{path.to_name}</span>
                    {!path.unlocked && <small>조건 미충족</small>}
                  </button>
                ))}
              </div>
            )}

            {next ? (
              <div className="hero-enhance-preview" role="region" aria-label="강화 적용 결과 미리보기">
                <div className="hero-enhance-preview-header">
                  <div className="hero-enhance-preview-unit">
                    <PieceImage pieceKey={current.key} name={current.name} />
                    <div>
                      <strong>{next.from_name}</strong>
                      <small>{currentLevel}강</small>
                    </div>
                  </div>
                  <span className="hero-enhance-arrow" aria-hidden="true">→</span>
                  <div className="hero-enhance-preview-unit">
                    <PieceImage pieceKey={next.to_key} name={next.to_name} />
                    <div>
                      <strong>{next.to_name}</strong>
                      <small>{currentLevel + 1}강 (경험 +1단계)</small>
                    </div>
                  </div>
                </div>

                {(currentSpec?.starting_stats || nextSpec?.starting_stats) && (
                  <p className="hero-enhance-preview-stats">
                    스탯 변화:{" "}
                    {currentSpec?.starting_stats
                      ? `체력 ${currentSpec.starting_stats[0]} / 공격력 ${currentSpec.starting_stats[1]}`
                      : "기본"}
                    {" → "}
                    {nextSpec?.starting_stats
                      ? `체력 ${nextSpec.starting_stats[0]} / 공격력 ${nextSpec.starting_stats[1]}`
                      : "기본"}
                  </p>
                )}

                {nextSpec?.presentation?.quick_movement && (
                  <p className="hero-enhance-preview-stats">
                    진화 후 행마: {nextSpec.presentation.quick_movement}
                  </p>
                )}

                {pieceAbilities(nextSpec).length > 0 && (
                  <p className="hero-enhance-preview-stats">
                    진화 후 능력: {pieceAbilities(nextSpec).join(", ")}
                  </p>
                )}

                <p>{next.effect}</p>

                {selectedCost && (
                  <p className="hero-enhance-preview-cost">
                    예상 소모: {itemName(selectedCost.item_id)} {selectedCost.count}개
                    {" "}(보유 {selectedCost.quantity} → {Math.max(0, selectedCost.quantity - selectedCost.count)}개)
                    {" · "}
                    {selectedCost.chance === 100
                      ? "100% 확정 진화"
                      : `${selectedCost.chance}% 확률 진화 (실패 시 강화석 소모)`}
                  </p>
                )}

                {!next.unlocked && (
                  <p className="hero-growth-lock">
                    영구 로스터 필요 · {next.required_pieces.filter((piece) => !piece.owned).map((piece) => piece.name).join(", ")}
                  </p>
                )}
              </div>
            ) : selectedPath && (
              <p className="hero-growth-empty">{selectedPath.to_name} · 현재 기물에서 바로 선택할 수 있는 다음 단계를 고르세요.</p>
            )}

            <fieldset className="hero-growth-costs" disabled={!canUseStones}>
              <legend>사용할 진화석</legend>
              {costs.map((option) => (
                <label key={`${option.stone}:${option.count}`}>
                  <input
                    type="radio"
                    name="hero-evolution-cost"
                    disabled={!canUseStones || option.quantity < option.count}
                    checked={cost?.stone === option.stone && cost.count === option.count}
                    onChange={() => setCost({ stone: option.stone, count: option.count })}
                  />
                  <ItemIcon image={option.item_id} />
                  <span>
                    {itemName(option.item_id)} {option.count}개 · {option.chance === 100 ? "100% 확정" : `${option.chance}%`}
                  </span>
                  <small>보유 {option.quantity}개</small>
                </label>
              ))}
              <button
                type="button"
                className="primary"
                disabled={!canUseStones || !next?.unlocked || !canPay || current.dead}
                onClick={() => {
                  if (next && cost && !current.dead) {
                    runAction(
                      {
                        type: "mode",
                        game_mode: state.game_mode,
                        command: {
                          type: "evolve",
                          piece_id: current.id,
                          target: next.to,
                          stone: cost.stone,
                          count: cost.count,
                        },
                      },
                      { action: "evolve", pieceId: current.id, expectedKind: next.to },
                    );
                  }
                }}
              >
                강화 실행
              </button>
            </fieldset>
          </>
        ) : (
          <p className="hero-growth-empty">강화할 수 있는 생존 기물이 없습니다. 허브에서 기물을 부활하거나 영입하세요.</p>
        )}
      </section>

      <section className="hero-growth-section hero-growth-conversion" aria-labelledby="hero-conversion-title">
        <h3 id="hero-conversion-title">{itemName(philosophers)} 변환</h3>
        <p>
          {itemName(imperfectEvolution)} {conversionCost}개 + {itemName(philosophers)} 1개 → {itemName(perfectEvolution)} {conversionOutput}개
        </p>
        <div className="hero-conversion-actions">
          <button
            type="button"
            className="primary"
            disabled={!canConvert}
            onClick={() => runAction(
              { type: "use_item", id: philosophers, target: { type: "none" } },
              { action: "convert" },
            )}
          >
            {itemName(perfectEvolution)} {conversionOutput}개로 변환
          </button>
          <small>
            보유 · {itemName(philosophers)} {philosophersQuantity}개 / {itemName(imperfectEvolution)} {imperfectQuantity}개
            {!canConvert && canUseStones && " (재료 부족)"}
          </small>
        </div>
      </section>

      <section className="hero-growth-section hero-growth-extraction" aria-labelledby="hero-extraction-title">
        <h3 id="hero-extraction-title">경험 추출</h3>
        {extractions.length > 0 && selectedExtraction && selectedExtractPiece ? (
          <>
            <p className="hero-extraction-help">직접 강화한 생존 기물을 선택해 초기 단계로 되돌리고 진화석을 회수합니다.</p>
            <div className="hero-extraction-targets" role="group" aria-label="경험 추출 대상 기물">
              {extractions.map((entry) => {
                const piece = alive.find((candidate) => candidate.id === entry.piece_id);
                if (!piece) return null;
                const active = entry.piece_id === selectedExtraction.piece_id;
                return (
                  <button
                    key={entry.piece_id}
                    type="button"
                    className={`hero-extraction-target ${active ? "is-selected" : ""}`}
                    aria-pressed={active}
                    onClick={() => setExtractPieceId(entry.piece_id)}
                  >
                    <PieceImage pieceKey={piece.key} name={piece.name} />
                    <span>{piece.name} · {piece.square}</span>
                    <small>→ {entry.root_name} ({entry.acquired.length}단계)</small>
                  </button>
                );
              })}
            </div>
            <p className="hero-extraction-preview">
              <strong>{selectedExtractPiece.name} → {selectedExtraction.root_name}</strong> · 강화 기록 {selectedExtraction.acquired.length}단계 초기화
            </p>
            <div className="hero-extraction-actions">
              {([
                [imperfectExtraction, itemName(imperfectEvolution), selectedExtraction.imperfect],
                [extraction, itemName(perfectEvolution), selectedExtraction.perfect],
              ] as const).map(([id, refundName, refundCount]) => (
                <button
                  type="button"
                  key={id}
                  className="primary"
                  disabled={!canExtractWith(id)}
                  onClick={() => runAction(
                    { type: "use_item", id, target: { type: "piece", id: selectedExtraction.piece_id } },
                    { action: "extract", pieceId: selectedExtraction.piece_id },
                  )}
                >
                  <ItemIcon image={id} />
                  <span>{itemName(id)} 사용 ({quantity(id)}개) · {refundName} {refundCount}개 반환</span>
                </button>
              ))}
            </div>
          </>
        ) : (
          <p className="hero-growth-empty">추출 가능한 강화 기물이 없습니다. 직접 강화한 생존 기물만 추출 대상으로 표시됩니다.</p>
        )}
      </section>
    </section>
  );
}
