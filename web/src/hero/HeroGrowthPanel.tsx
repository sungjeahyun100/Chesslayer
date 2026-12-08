import { useEffect, useRef, useState } from "react";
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

export function HeroGrowthPanel({ state, send, onClose }: {
  state: Snapshot;
  send: (command: Command) => boolean;
  onClose: () => void;
}) {
  const panel = useRef<HTMLDialogElement>(null);
  const [pieceId, setPieceId] = useState<number>();
  const [extractPieceId, setExtractPieceId] = useState<number>();
  const [selection, setSelection] = useState<{ from: number; to: number }>();
  const [cost, setCost] = useState<EvolutionCost>();
  const [feedback, setFeedback] = useState<ActionFeedback | null>(null);

  useEffect(() => {
    const dialog = panel.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);

  const growth = getHeroGrowthView(state);
  const canUseOnMap = state.phase === "map" && growth !== null;
  const alive = state.rest_options.filter((piece) => !piece.dead);
  const current = alive.find((piece) => piece.id === pieceId) ?? alive[0];
  useEffect(() => { setSelection(undefined); }, [current?.id, current?.kind]);

  const target = selection?.from === current?.kind ? selection?.to : undefined;
  const paths = state.upgrade_paths.filter((path) => path.from === current?.kind);
  const next = paths.find((path) => path.to === target);
  const selectedPath = state.upgrade_paths.find((path) => path.to === target);
  const currentExtraction = growth?.extractions.find((entry) => entry.piece_id === current?.id);

  const extractions = growth?.extractions ?? [];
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
  const perfectQuantity = quantity(perfectEvolution);
  const philosophersQuantity = quantity(philosophers);
  const conversionCost = growth?.conversion_cost ?? 4;

  const canPay = Boolean(cost && cost.count <= (cost.stone === "perfect" ? perfectQuantity : imperfectQuantity));
  const costs: { id: string; name: string; stone: EvolutionCost["stone"]; count: number; chance: number; quantity: number }[] = [
    ...(growth?.imperfect_chances ?? []).map((chance, index) => ({
      id: imperfectEvolution,
      name: itemName(imperfectEvolution),
      stone: "imperfect" as const,
      count: index + 1,
      chance,
      quantity: imperfectQuantity,
    })),
    {
      id: perfectEvolution,
      name: itemName(perfectEvolution),
      stone: "perfect",
      count: 1,
      chance: 100,
      quantity: perfectQuantity,
    },
  ];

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
      ? `${itemName(philosophers)} 변환 완료 · ${itemName(perfectEvolution)} 1개 획득`
      : (newLogs.at(-1) ?? state.log.at(-1));
  const isFailure = Boolean(
    feedback?.action === "evolve"
    && feedback.pieceId !== undefined
    && feedback.expectedKind !== undefined
    && state.rest_options.find((piece) => piece.id === feedback.pieceId)?.kind !== feedback.expectedKind,
  );
  const resultKind = !feedback ? undefined : isFailure ? "failure" : "success";

  const canConvert = canUseOnMap && Boolean(held(philosophers)?.usable);
  const canExtractWith = (id: string) => Boolean(
    canUseOnMap
    && selectedExtraction
    && held(id)?.targets.some((entry) => entry.type === "piece" && entry.id === selectedExtraction.piece_id),
  );

  return (
    <dialog
      ref={panel}
      className="battle-rewards hero-growth"
      aria-labelledby="hero-growth-title"
      onCancel={(event) => { event.preventDefault(); onClose(); }}
    >
      <div className="rest-detail-heading">
        <h2 id="hero-growth-title">기물 성장 · 강화석</h2>
        <button type="button" className="text-button" onClick={onClose}>닫기 ×</button>
      </div>

      {!canUseOnMap && (
        <p className="hero-growth-phase-warning" role="alert">
          지도 상태에서만 강화석과 추출석을 사용할 수 있습니다.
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

      <section className="hero-growth-section hero-growth-conversion" aria-labelledby="hero-conversion-title">
        <h3 id="hero-conversion-title">{itemName(philosophers)} 변환</h3>
        <p>
          {itemName(imperfectEvolution)} {conversionCost}개 + {itemName(philosophers)} 1개 → {itemName(perfectEvolution)} 1개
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
            {itemName(perfectEvolution)} 1개로 변환
          </button>
          <small>
            보유 · {itemName(philosophers)} {philosophersQuantity}개 / {itemName(imperfectEvolution)} {imperfectQuantity}개
            {!canConvert && canUseOnMap && " (재료 부족)"}
          </small>
        </div>
      </section>

      {current && (
        <section className="hero-growth-section hero-growth-evolution" aria-labelledby="hero-evolution-title">
          <h3 id="hero-evolution-title">진화석 강화</h3>
          <label className="hero-growth-piece">
            <PieceImage pieceKey={current.key} name={current.name} />
            <span>성장 기물</span>
            <select
              aria-label="성장 기물"
              value={current.id}
              onChange={(event) => setPieceId(Number(event.target.value))}
            >
              {alive.map((piece) => (
                <option key={piece.id} value={piece.id}>
                  {piece.name} · {piece.square}{piece.upgrades.length > 0 ? ` (강화 ${piece.upgrades.length}단계)` : ""}
                </option>
              ))}
            </select>
          </label>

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
            <div className="hero-growth-path">
              <h4>{next.from_name} → {next.to_name}</h4>
              <p>{next.effect}</p>
              {!next.unlocked && (
                <p className="hero-growth-lock">
                  영구 로스터 필요 · {next.required_pieces.filter((piece) => !piece.owned).map((piece) => piece.name).join(", ")}
                </p>
              )}
            </div>
          ) : selectedPath && (
            <p className="hero-growth-empty">{selectedPath.to_name} · 현재 기물에서 바로 선택할 수 있는 다음 단계를 고르세요.</p>
          )}

          <fieldset className="hero-growth-costs" disabled={!canUseOnMap}>
            <legend>사용할 진화석</legend>
            {costs.map((option) => (
              <label key={`${option.stone}:${option.count}`}>
                <input
                  type="radio"
                  name="hero-evolution-cost"
                  disabled={!canUseOnMap || option.quantity < option.count}
                  checked={cost?.stone === option.stone && cost.count === option.count}
                  onChange={() => setCost({ stone: option.stone, count: option.count })}
                />
                <ItemIcon image={option.id} />
                <span>
                  {option.name} {option.count}개 · {option.chance === 100 ? "100% 확정" : `${option.chance}%`}
                </span>
                <small>보유 {option.quantity}개</small>
              </label>
            ))}
            <button
              type="button"
              className="primary"
              disabled={!canUseOnMap || !next?.unlocked || !canPay}
              onClick={() => {
                if (next && cost) {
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
        </section>
      )}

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
    </dialog>
  );
}
