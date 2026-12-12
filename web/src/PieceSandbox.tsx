import { useEffect, useMemo, useRef, useState } from "react";
import { WebSandbox } from "./wasm/chesslayer_web";
import { ChessBoard, BoardSquare, squareName } from "./board/ChessBoard";
import { PieceImage } from "./PieceImage";
import { PromotionPicker } from "./PromotionPicker";
import { SandboxCardCatalog, SandboxCardHand } from "./SandboxCards";
import { buildUpgradeTree } from "./upgradeTree";
import type { CompendiumPiece, CompendiumSquad } from "./Compendium";
import type { Ability, Card, CellEffect, Character, Piece, PileCard, RestOption, UpgradePath } from "./types";

type BoardPiece = { id: number; kind: number; key: string; image_key?: string; name: string; description: string; owner: number; cell: number; statuses: Piece["statuses"]; dice_roll: number | null; ward: boolean; stats: NonNullable<Piece["stats"]> };
type BoardAction = { index: number; target: number; capture: boolean; special: boolean; promotion: number | null; route: number[] | null };
type BoardSnapshot = {
  pieces: BoardPiece[]; actions: BoardAction[]; abilities: Ability[]; choice: { name: string; targets: number[]; can_finish: boolean } | null;
  cell_effects: CellEffect[];
  events: string[]; relics: string[]; mana: number; ammo: number;
  hand: Card[]; deck: PileCard[]; draw_count: number; discard_count: number; exhausted_count: number;
};
type CardSelection = { target?: number; targets?: number[]; upgrades?: [number, number][]; name?: string };
type CardChoice = { id: number; targets: number[]; upgrades: [number, number][]; upgradeFocus: number | null; name: string };

function rootFor(squad: CompendiumSquad, kind: number) {
  for (const root of squad.pieces.filter((piece) => piece.starting)) {
    const seen = new Set([root.kind]);
    let size = -1;
    while (size !== seen.size) {
      size = seen.size;
      for (const piece of squad.pieces) if (seen.has(piece.kind)) piece.upgrades.forEach((edge) => seen.add(edge.to));
    }
    if (seen.has(kind)) return root.kind;
  }
  return kind;
}

export function PieceSandbox({ choices, entries, onBack }: {
  choices: Character[]; entries: CompendiumSquad[]; onBack: () => void;
}) {
  const [selectedSquad, setSelectedSquad] = useState("");
  const squad = entries.find((entry) => entry.id === selectedSquad) ?? entries[0];
  return <main className="sandbox-page sandbox-v2">
    <div className="sandbox-heading">
      <div><button className="text-button" onClick={onBack}>← 처음으로</button><h1>기물 테스트장</h1></div>
      {entries.length > 1
        ? <label>부대 <select value={squad?.id} onChange={(event) => setSelectedSquad(event.target.value)}>
          {entries.map((entry) => <option key={entry.id} value={entry.id}>
            {choices.find((choice) => choice.id === entry.id)?.name ?? entry.id}
          </option>)}
        </select></label>
        : <span className="sandbox-note">원정 기록과 분리된 실험 보드</span>}
    </div>
    {squad && <SandboxSession key={squad.id} squad={squad} />}
  </main>;
}

function SandboxSession({ squad }: { squad: CompendiumSquad }) {
  const [engine, setEngine] = useState<WebSandbox | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    try {
      const sandbox = WebSandbox.for_mode(squad.id);
      setEngine(sandbox);
      return () => sandbox.free();
    } catch (cause) {
      setError(String(cause));
    }
  }, [squad.id]);
  if (error) return <p className="sandbox-v2-error" role="alert">{error}</p>;
  return engine ? <SandboxBoard engine={engine} squad={squad} /> : null;
}

function SandboxBoard({ engine, squad }: { engine: WebSandbox; squad: CompendiumSquad }) {
  const origins = useRef(new Map<number, number>());
  const [rootKind, setRootKind] = useState<number | null>(null);
  const [kind, setKind] = useState<number | null>(null);
  const [owner, setOwner] = useState(0);
  const [placing, setPlacing] = useState(true);
  const [selected, setSelected] = useState<number | null>(null);
  const [abilityChoice, setAbilityChoice] = useState<{ id: Ability["id"]; targets: number[] } | null>(null);
  const [hoveredAction, setHoveredAction] = useState<number | null>(null);
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState("");
  const [cardChoice, setCardChoice] = useState<CardChoice | null>(null);
  const [actionChoice, setActionChoice] = useState<{ from: number; actions: BoardAction[] } | null>(null);
  const [promotion, setPromotion] = useState<{ from: number; actions: BoardAction[] } | null>(null);
  const snapshot: BoardSnapshot = useMemo(() => JSON.parse(engine.snapshot(selected ?? undefined)), [engine, revision, selected]);
  const starters = squad.pieces.filter((piece) => piece.sandbox_available);
  const root = starters.find((piece) => piece.kind === rootKind) ?? starters[0];
  const chosen = starters.find((piece) => piece.kind === kind) ?? root;
  const boardPiece = snapshot.pieces.find((piece) => piece.cell === selected);
  const targetCard = snapshot.hand.find((card) => card.id === cardChoice?.id && !card.disabled_reason);
  const activeAbility = snapshot.abilities.find((ability) => ability.id === abilityChoice?.id);
  const abilityPreview = activeAbility?.targets.find((target) => target.cell === hoveredAction)
    ?? (activeAbility?.targets.length === 1 ? activeAbility.targets[0] : undefined);
  const paths: UpgradePath[] = useMemo(() => squad.pieces.flatMap((piece) => piece.upgrades.map((edge) => ({
    ...edge, key: `${edge.from}-${edge.to}`, unlocked: true,
    required_pieces: edge.required_pieces.map((required) => ({ ...required, owned: true })),
  }))), [squad]);
  const restPiece: RestOption | null = root ? { id: 0, kind: root.kind, key: root.key, name: root.name,
    description: root.description, cell: null, origin: null, square: "", upgrades: [], ward: false,
    can_upgrade: false, can_revive: false, dead: false, statuses: [] } : null;
  const tree = useMemo(() => restPiece ? buildUpgradeTree(paths, restPiece) : null, [paths, root?.kind]);
  const nodes = tree?.nodes.slice().sort((a, b) => a.depth - b.depth || a.kind - b.kind) ?? [];
  const visibleActions = targetCard || activeAbility ? [] : snapshot.actions.filter((action) => !action.special);
  const actionTargets = new Map(visibleActions.map((action) => [action.target, action]));


  function run(operation: () => void, keepSelection = false): boolean {
    try {
      operation(); setRevision((value) => value + 1); setError("");
      if (!keepSelection) { setSelected(null); setAbilityChoice(null); setCardChoice(null); }
      return true;
    } catch (cause) { setError(String(cause)); return false; }
  }
  function selectBoardPiece(piece: BoardPiece) {
    setSelected(piece.cell); setPlacing(false); setAbilityChoice(null); setError("");
    setRootKind(origins.current.get(piece.id) ?? rootFor(squad, piece.kind)); setKind(piece.kind);
  }
  function chooseRoot(piece: CompendiumPiece) {
    setRootKind(piece.kind); setKind(piece.kind); setSelected(null); setPlacing(true); setAbilityChoice(null); setCardChoice(null);
  }
  function chooseVersion(next: number) {
    if (boardPiece) {
      if (!run(() => engine.change_kind(boardPiece.cell, next), true)) return;
      setPlacing(false); setAbilityChoice(null);
    } else setPlacing(true);
    setKind(next);
  }
  function useCard(id: number, selection: CardSelection = {}) {
    run(() => engine.play_card(id, JSON.stringify(selection)));
  }
  function chooseCard(card: Card) {
    if (card.disabled_reason) return;
    if (!card.definition.targeted) { useCard(card.id); return; }
    setCardChoice(card.id === cardChoice?.id ? null : { id: card.id, targets: [], upgrades: [], upgradeFocus: null, name: "폰" });
    setSelected(null); setPlacing(false); setAbilityChoice(null); setError("");
  }
  function selectCardTarget(card: Card, choice: CardChoice, target: number) {
    if (!card.targets.includes(target)) { setError("강조된 카드 대상을 선택하세요."); return; }
    setError("");
    if (card.definition.selection_mode === "upgrade") {
      setCardChoice({ ...choice, upgradeFocus: target });
    } else if (card.definition.selection_mode === "multiple") {
      setCardChoice({ ...choice, targets: choice.targets.includes(target) ? choice.targets.filter((id) => id !== target) : [...choice.targets, target] });
    } else if (card.definition.requires_name) {
      setCardChoice({ ...choice, targets: [target] });
    } else useCard(card.id, { target });
  }
  function confirmCard(card: Card, choice: CardChoice) {
    if (card.definition.selection_mode === "upgrade") useCard(card.id, { upgrades: choice.upgrades });
    else if (card.definition.selection_mode === "multiple") useCard(card.id, { targets: choice.targets });
    else useCard(card.id, { target: choice.targets[0], name: choice.name });
  }
  function useAbility(from: number, ability: Ability, targets: number[]) {
    run(() => engine.use_ability(from, ability.id, JSON.stringify(targets)));
  }
  function clickCell(cell: number) {
    const piece = snapshot.pieces.find((piece) => piece.cell === cell);
    const targetId = piece?.id ?? 10000 + cell;
    if (snapshot.choice) {
      if (snapshot.choice.targets.includes(targetId)) run(() => engine.resolve_choice(targetId));
      else setError("강조된 효과 대상을 선택하세요.");
      return;
    }
    if (targetCard && cardChoice) { selectCardTarget(targetCard, cardChoice, targetId); return; }
    if (selected !== null && !placing) {
      if (activeAbility && abilityChoice && activeAbility.targets.some((target) => target.cell === cell)) {
        if (activeAbility.max_targets === 1) useAbility(selected, activeAbility, [cell]);
        else if (abilityChoice.targets.includes(cell)) {
          setAbilityChoice({ ...abilityChoice, targets: abilityChoice.targets.filter((target) => target !== cell) });
        } else if (abilityChoice.targets.length < activeAbility.max_targets) {
          setAbilityChoice({ ...abilityChoice, targets: [...abilityChoice.targets, cell] });
        }
        return;
      }
      const actions = visibleActions.filter((action) => action.target === cell);
      if (actions.length) {
        if (actions.length > 1 && actions.some((action) => action.promotion !== null)) setPromotion({ from: selected, actions });
        else if (actions.length > 1) setActionChoice({ from: selected, actions });
        else run(() => engine.act(selected, actions[0].index));
        return;
      }
    }
    if (piece) { selectBoardPiece(piece); return; }
    if (placing && chosen) {
      if (run(() => engine.place(chosen.kind, owner, cell), true)) {
        const placed = (JSON.parse(engine.snapshot(undefined)) as BoardSnapshot).pieces.find((piece) => piece.cell === cell);
        if (placed && root) origins.current.set(placed.id, root.kind);
        setSelected(cell); setPlacing(false);
      }
    } else { setSelected(null); setAbilityChoice(null); }
  }
  return <>
    <div className="sandbox-v2-layout">
      <aside className="sandbox-v2-pieces">
        <h2>기물 · 강화</h2>
        <div className="sandbox-v2-starters" aria-label="모든 기물 목록">
          {starters.map((piece) => <button key={piece.kind} className={root?.kind === piece.kind ? "selected" : ""} onClick={() => chooseRoot(piece)}>
            <PieceImage pieceKey={piece.key} name={piece.name} /><span>{piece.name}</span></button>)}
        </div>
        {chosen && <div className="sandbox-v2-piece-info"><PieceImage pieceKey={chosen.key} name={chosen.name} /><div><strong>{chosen.name}</strong><p>{chosen.description}</p></div></div>}
        <div className="sandbox-v2-tree" aria-label="강화 트리">
          <strong>강화 경로</strong>
          {nodes.map((node) => <button key={node.kind} className={chosen?.kind === node.kind ? "selected" : ""}
            style={{ marginLeft: Math.min(node.depth * 12, 36) }} onClick={() => chooseVersion(node.kind)} aria-pressed={chosen?.kind === node.kind}>
            <PieceImage pieceKey={node.key} name={node.name} /><span>{node.name}<small>{node.depth === 0 ? "기본" : `${node.depth}단계`}</small></span></button>)}
          {!nodes.length && <small>강화 경로가 없습니다.</small>}
        </div>
      </aside>
      <section className="sandbox-v2-center">
        <div className="sandbox-v2-toolbar"><div role="group" aria-label="배치 진영"><button className={owner === 0 ? "selected" : ""} onClick={() => { setOwner(0); setPlacing(true); setSelected(null); setAbilityChoice(null); setCardChoice(null); }}>백 배치</button><button className={owner === 1 ? "selected" : ""} onClick={() => { setOwner(1); setPlacing(true); setSelected(null); setAbilityChoice(null); setCardChoice(null); }}>흑 배치</button></div>
          <span className="sandbox-resources">마나 {snapshot.mana} · 포탄량 {snapshot.ammo} / 10</span>
          <button className={placing ? "selected" : ""} onClick={() => { setPlacing(true); setSelected(null); setAbilityChoice(null); setCardChoice(null); }}>기물 배치</button>
          <button onClick={() => run(() => engine.progress_effects(), true)}>효과 진행</button>
          <button onClick={() => { if (run(() => engine.clear())) origins.current.clear(); }}>보드 초기화</button></div>
        <ChessBoard className="sandbox-v2-board" role="group" aria-label="기물 테스트 체스판"
          renderSquare={(cell) => {
            const piece = snapshot.pieces.find((piece) => piece.cell === cell);
            const action = actionTargets.get(cell);
            const abilityTarget = activeAbility?.targets.find((target) => target.cell === cell);
            const fallout = snapshot.cell_effects.find((effect) => effect.cell === cell && effect.id === "fallout");
            const pathIndex = abilityPreview?.paths.findIndex((path) => path.includes(cell)) ?? -1;
            const targetId = piece?.id ?? 10000 + cell;
            const effectCandidate = (snapshot.choice ?? targetCard)?.targets.includes(targetId);
            const staged = abilityChoice?.targets.includes(cell)
              || (cardChoice && (cardChoice.targets.includes(targetId) || cardChoice.upgrades.some(([id]) => id === targetId)));
            return <BoardSquare cell={cell} key={cell} data-legal={!!action || undefined}
              className={`${selected === cell ? "selected" : ""} ${action ? "legal" : ""} ${effectCandidate || abilityTarget ? "targetable" : ""} ${staged ? "card-staged" : ""} ${fallout ? "fallout-cell" : ""} ${abilityPreview?.blast.includes(cell) ? "blast-preview" : ""} ${pathIndex >= 0 ? `pierce-path path-${pathIndex}` : ""}`}
              aria-label={`${squareName(cell)} ${piece ? `${piece.owner === 0 ? "백" : "흑"} ${piece.stats.name ?? piece.name}${piece.dice_roll ? ` 주사위 ${piece.dice_roll}` : ""}` : "빈 칸"}${fallout ? ` 방사성 낙진 ${fallout.remaining}라운드` : ""}${effectCandidate || abilityTarget ? " 대상 선택 가능" : ""}${action ? action.capture ? " 포획 가능" : " 이동 가능" : ""}`}
              onMouseEnter={() => { if (abilityTarget) setHoveredAction(cell); }}
              onMouseLeave={() => { if (hoveredAction === cell) setHoveredAction(null); }}
              onClick={() => clickCell(cell)}>
              {action && <span className={action.capture ? "capture-dot" : "move-dot"} />}
              {abilityTarget && <span className="aim-target">{abilityTarget.chance === null ? "✦" : `${abilityTarget.chance}%`}</span>}
              {piece && <PieceImage pieceKey={piece.image_key ?? piece.key} owner={piece.owner} name={piece.name} />}
              {piece?.dice_roll && <span className="dice-mark" title={`주사위 ${piece.dice_roll} · 현재 행마`}>🎲{piece.dice_roll}</span>}
              {piece?.ward && <span className="sandbox-v2-ward" title="가호">✦</span>}
              {fallout && <span className="fallout-badge" title={`방사성 낙진 · 남은 ${fallout.remaining}라운드`}>{fallout.remaining}</span>}
            </BoardSquare>;
          }}
        />
        <div className="sandbox-v2-selection">
          {snapshot.choice ? <><strong>{snapshot.choice.name}</strong>{snapshot.choice.can_finish && <button onClick={() => run(() => engine.resolve_choice(0))}>능력 완료</button>}</> :
            targetCard && cardChoice ? <><strong>{targetCard.definition.name}</strong><span>강조된 카드 대상을 선택하세요.</span>
              {targetCard.definition.requires_name && <label>이번 턴 이름 <input value={cardChoice.name} onChange={(event) => setCardChoice({ ...cardChoice, name: event.target.value })} /></label>}
              {targetCard.upgrade_options.filter(({ id }) => id === cardChoice.upgradeFocus).map(({ id, target }) => <button key={target} type="button" onClick={() => setCardChoice({ ...cardChoice, upgradeFocus: null, upgrades: [...cardChoice.upgrades.filter(([other]) => id !== other), [id, target]] })}>{starters.find((piece) => piece.kind === target)?.name ?? target}</button>)}
              {(cardChoice.targets.length > 0 || cardChoice.upgrades.length > 0) && <button type="button" onClick={() => confirmCard(targetCard, cardChoice)}>확인</button>}
              <button type="button" onClick={() => { setCardChoice(null); setError(""); }}>카드 선택 취소</button></> :
            boardPiece ? <><strong>{boardPiece.owner === 0 ? "백" : "흑"} {boardPiece.stats.name ?? boardPiece.name} · {squareName(boardPiece.cell)}</strong>
              <span>체력 {boardPiece.stats.health}/{boardPiece.stats.max_health} · 공격력 {boardPiece.stats.attack} · 행마권 {boardPiece.stats.move_rights}</span>
              <span>{[boardPiece.dice_roll ? `🎲 ${boardPiece.dice_roll} · ${["폰", "나이트", "비숍", "룩", "퀸", "킹"][boardPiece.dice_roll - 1]} 행마` : "", boardPiece.ward ? "가호" : "", ...boardPiece.statuses.map((status) => status.label)].filter(Boolean).join(" · ") || (snapshot.actions.length ? "표시된 칸으로 이동할 수 있습니다." : "현재 배치에서 가능한 행동이 없습니다.")}</span>
              {snapshot.abilities.map((ability) => {
                const targetless = ability.min_targets === 0 && ability.max_targets === 0;
                const usable = targetless || ability.targets.length >= ability.min_targets;
                return <button key={ability.id} className={activeAbility?.id === ability.id ? "selected" : ""}
                  title={ability.description} disabled={!usable} onClick={() => {
                    setHoveredAction(null);
                    if (targetless) {
                      useAbility(boardPiece.cell, ability, []);
                      return;
                    }
                    setAbilityChoice(activeAbility?.id === ability.id ? null : { id: ability.id, targets: [] });
                  }}>
                  {ability.name} · {targetless ? "즉시 발동" : !usable ? "대상 없음" : ability.targets.length === 1 && ability.targets[0].blast.length > 0 ? "범위 보기" : `${ability.targets.length}곳`}
                </button>;
              })}
              {activeAbility && abilityChoice && activeAbility.max_targets > 1 && <button type="button"
                disabled={abilityChoice.targets.length < activeAbility.min_targets} onClick={() => useAbility(boardPiece.cell, activeAbility, abilityChoice.targets)}>능력 확정</button>}
              <button onClick={() => run(() => engine.remove(boardPiece.cell))}>기물 제거</button></> :
              <span>{placing ? `${chosen?.name ?? "기물"}을 배치할 빈 칸을 선택하세요.` : "기물을 선택하면 합법적인 행동이 표시됩니다."}</span>}
        </div>
        {error && <p className="sandbox-v2-error" role="alert">{error}</p>}
        {snapshot.events.length > 0 && <p className="sandbox-v2-event" role="status">{snapshot.events.at(-1)}</p>}
        {squad.cards.length > 0 && <SandboxCardHand hand={snapshot.hand} selected={targetCard?.id ?? null} mana={snapshot.mana}
          drawCount={snapshot.draw_count} discardCount={snapshot.discard_count} exhaustedCount={snapshot.exhausted_count}
          drawCard={() => run(() => engine.draw_card(), true)} setMana={(amount) => { if (amount !== snapshot.mana) run(() => engine.set_mana(amount), true); }} chooseCard={chooseCard} />}
      </section>
      {(squad.cards.length > 0 || squad.relics.length > 0) && <SandboxCardCatalog squad={squad} deck={snapshot.deck} relics={snapshot.relics}
        addToHand={(kind) => run(() => engine.add_to_hand(kind), true)} addToDeck={(kind) => run(() => engine.add_card(kind), true)}
        removeFromDeck={(id) => run(() => engine.remove_card(id), true)} clearDeck={() => run(() => engine.clear_deck(), true)}
        setRelic={(id, enabled) => run(() => engine.set_relic(id, enabled), true)} />}
    </div>
    {promotion && <div className="sandbox-promotion"><PromotionPicker square={squareName(promotion.actions[0].target)} options={promotion.actions.filter((action) => action.promotion !== null).map((action) => {
      const piece = squad.pieces.find((piece) => piece.kind === action.promotion);
      return { kind: action.promotion!, key: piece?.key ?? "pawn", name: piece?.name ?? "승격", description: piece?.description ?? "" };
    })} onChoose={(next) => { const action = promotion.actions.find((action) => action.promotion === next)!;
      run(() => engine.act(promotion.from, action.index)); setPromotion(null); }} onCancel={() => setPromotion(null)} /></div>}
    {actionChoice && <div className="sandbox-promotion"><section className="sandbox-action-picker" role="dialog" aria-label="행동 선택"><div><strong>{squareName(actionChoice.actions[0].target)} · 행동 선택</strong><button onClick={() => setActionChoice(null)}>취소</button></div>
      {actionChoice.actions.map((action, order) => <button key={action.index} onClick={() => { run(() => engine.act(actionChoice.from, action.index)); setActionChoice(null); }}>{order + 1}. {action.capture ? "이동·포획" : "이동"}{action.route?.length ? ` · ${action.route.map(squareName).join(" → ")}` : ""}</button>)}
    </section></div>}
  </>;
}
