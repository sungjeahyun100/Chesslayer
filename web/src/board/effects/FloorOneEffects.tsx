import type { CombatPlan } from "../../game/combatPlan";
import { PieceImage } from "../../PieceImage";
import type { EffectHit, Piece } from "../../types";
import { cellCenterPercent, cellCenterPoint, cellTopLeftPercent, type SubspaceCellCoord } from "../boardCoords";
import { StatusBadges } from "../StatusBadges";

const clamp = (value: number) => Math.max(0, Math.min(1, value));
const smooth = (t: number) => t * t * (3 - 2 * t);

export function HitFeedback({
  hits,
  victims,
  subspaceCells,
  showHeal = false,
}: {
  hits: EffectHit[];
  victims?: Piece[];
  subspaceCells?: SubspaceCellCoord[];
  showHeal?: boolean;
}) {
  return <>
    {hits.map((hit) => {
      const delta = hit.hp_after - hit.hp_before;
      const damage = Math.max(0, -delta);
      const heal = showHeal ? Math.max(0, delta) : 0;
      const center = cellCenterPercent(hit.cell, subspaceCells);
      return <span key={`${hit.piece_id}-${hit.cell}`} className="combat-hit-feedback"
        data-hit-piece={hit.piece_id} data-hit-cell={hit.cell} data-hp-after={hit.hp_after}
        style={center}>
        {damage > 0 && <>
          <span className="combat-impact combat-impact-hit" />
          <span className={`combat-damage-pop${hit.hp_after <= 0 ? " lethal" : ""}`}>-{damage}</span>
        </>}
        {heal > 0 && <>
          <span className="combat-heal-aura" />
          <span className="combat-heal-pop">+{heal}</span>
        </>}
      </span>;
    })}
    {victims?.map((victim) => <span key={victim.id} className="combat-vanish-piece"
      data-vanish-piece={victim.id} data-cell={victim.cell}
      style={cellTopLeftPercent(victim.cell, subspaceCells)}>
      <PieceImage pieceKey={victim.image_key ?? victim.key} owner={victim.owner} />
    </span>)}
  </>;
}

export function CorpseSpawnOverlay({ plan }: { plan: CombatPlan }) {
  const created = plan.corpseChanges?.filter((change) => change.change === "created") ?? [];
  if (!created.length) return null;
  return <>
    {created.map((change) => {
      const center = cellCenterPercent(change.cell, plan.subspaceCells);
      return <span key={`${change.piece_id}-${change.cell}`} className="combat-corpse-spawn"
        data-effect-id="corpse_spawn" data-cell={change.cell} style={center}>
        {plan.actor && <span className="combat-ghost-afterimage">
          <PieceImage pieceKey={plan.actor.image_key ?? plan.actor.key} owner={plan.actor.owner} />
        </span>}
        <span className="combat-corpse-mist" />
        <span className="combat-corpse-emergent">
          <PieceImage pieceKey="corpse" owner={2} />
        </span>
      </span>;
    })}
  </>;
}

export function SubspacePortalOverlay({ plan }: { plan: CombatPlan }) {
  if (!plan.subspaceTransition) return null;
  const fromPos = cellCenterPercent(plan.origin, plan.subspaceCells);
  const toPos = cellCenterPercent(plan.target, plan.subspaceCells);
  return <>
    <span className={`combat-subspace-portal ${plan.subspaceTransition}`} data-cell={plan.origin} style={fromPos} />
    <span className={`combat-subspace-portal ${plan.subspaceTransition} dest`} data-cell={plan.target} style={toPos} />
  </>;
}

function PositionShiftEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const relocations = plan.relocations ?? [];
  const swapped = elapsed >= plan.impact;
  const phaseT = swapped
    ? clamp((elapsed - plan.impact) / Math.max(1, plan.duration - plan.impact))
    : clamp(elapsed / Math.max(1, plan.impact));
  const [first, second] = relocations;
  const a = first ? cellCenterPoint(first.from, plan.subspaceCells) : cellCenterPoint(plan.origin, plan.subspaceCells);
  const b = first ? cellCenterPoint(first.to, plan.subspaceCells) : cellCenterPoint(plan.target, plan.subspaceCells);
  return <>
    {first && second && <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-warp-links">
      <line className="combat-warp-line" x1={a.x} y1={a.y} x2={b.x} y2={b.y} />
    </svg>}
    {relocations.map((rel) => {
      const activeCell = swapped ? rel.to : rel.from;
      const scale = swapped ? 0.45 + 0.55 * smooth(phaseT) : 1 - 0.65 * smooth(phaseT);
      const opacity = swapped ? 0.25 + 0.75 * smooth(phaseT) : 1 - 0.85 * smooth(phaseT);
      return <span key={`${rel.piece.id}-${activeCell}`} className={`combat-warp-slot ${swapped ? "reappear" : "vanish"}`}
        data-cell={activeCell} data-piece-id={rel.piece.id}
        style={cellTopLeftPercent(activeCell, plan.subspaceCells)}>
        <span className="combat-warp-ring" />
        <span className="combat-warp-piece" style={{ transform: `scale(${scale})`, opacity }}>
          <PieceImage pieceKey={rel.piece.image_key ?? rel.piece.key} owner={rel.piece.owner} />
          <StatusBadges piece={rel.piece} />
        </span>
      </span>;
    })}
  </>;
}

function UnequalExchangeEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const corpses = (plan.corpseChanges ?? []).filter((change) => change.change === "consumed");
  const hits = plan.hits ?? [];
  const gathered = elapsed >= plan.impact;
  const gatherT = smooth(clamp(elapsed / Math.max(1, plan.impact)));
  const targets = hits.length ? hits.map((hit) => hit.cell) : [plan.origin];
  return <>
    {!gathered && <>
      {corpses.map((corpse) => <span key={`${corpse.piece_id}-${corpse.cell}`}
        className="combat-corpse-consume" data-cell={corpse.cell}
        style={cellCenterPercent(corpse.cell, plan.subspaceCells)} />)}
      <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-soul-streams">
        {corpses.flatMap((corpse, cIdx) => {
          const destCell = targets[cIdx % targets.length];
          const from = cellCenterPoint(corpse.cell, plan.subspaceCells);
          const to = cellCenterPoint(destCell, plan.subspaceCells);
          const midX = (from.x + to.x) / 2 + (cIdx % 2 === 0 ? 0.45 : -0.45);
          const midY = (from.y + to.y) / 2 - 0.35;
          const t = gatherT;
          const x = (1 - t) * (1 - t) * from.x + 2 * (1 - t) * t * midX + t * t * to.x;
          const y = (1 - t) * (1 - t) * from.y + 2 * (1 - t) * t * midY + t * t * to.y;
          return <g key={`${corpse.piece_id}-${destCell}`}>
            <path className="combat-soul-trail" d={`M ${from.x} ${from.y} Q ${midX} ${midY} ${to.x} ${to.y}`} />
            <circle className="combat-soul-orb" cx={x} cy={y} r=".16" />
          </g>;
        })}
      </svg>
    </>}
    {gathered && <HitFeedback hits={hits} victims={plan.victims} subspaceCells={plan.subspaceCells} />}
  </>;
}

function VampirismEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const hits = plan.hits ?? [];
  const victimHit = hits.find((hit) => hit.piece_id !== plan.actor?.id && hit.hp_after < hit.hp_before);
  const victimCell = victimHit?.cell ?? plan.target;
  const from = cellCenterPoint(victimCell, plan.subspaceCells);
  const to = cellCenterPoint(plan.origin, plan.subspaceCells);
  const resolved = elapsed >= plan.impact;
  const flightT = clamp(elapsed / Math.max(1, plan.impact));

  if (plan.result === "ward") {
    return <>
      {!resolved && <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-vampire-drain">
        <line className="combat-vampire-strand warded" x1={to.x} y1={to.y} x2={from.x} y2={from.y} />
      </svg>}
      {resolved && <span className="combat-ward" style={cellCenterPercent(victimCell, plan.subspaceCells)}><span>✝</span></span>}
    </>;
  }

  return <>
    {!resolved && <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-vampire-drain">
      <line className="combat-vampire-strand" x1={from.x} y1={from.y} x2={to.x} y2={to.y} />
      {[0, 0.2, 0.4, 0.6].map((offset, idx) => {
        const t = clamp((flightT - offset * 0.35) / 0.65);
        if (t <= 0) return null;
        const curve = Math.sin(t * Math.PI) * (idx % 2 === 0 ? 0.26 : -0.26);
        const x = from.x + (to.x - from.x) * t + curve;
        const y = from.y + (to.y - from.y) * t - Math.sin(t * Math.PI) * 0.18;
        return <circle key={idx} className="combat-blood-particle" cx={x} cy={y} r={0.14 - t * 0.04} />;
      })}
    </svg>}
    {resolved && <HitFeedback hits={hits} victims={plan.victims} subspaceCells={plan.subspaceCells} showHeal />}
  </>;
}

function ConcealedEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  if (plan.kind === "concealed_shift") {
    return <span className="combat-concealed-shimmer" data-effect-id="conceal_position" />;
  }
  const impacted = elapsed >= plan.impact;
  const center = cellCenterPercent(plan.target, plan.subspaceCells);
  return <>
    <span className="combat-concealed-ripple" data-cell={plan.target} style={center} />
    {impacted && plan.result === "ward" && <span className="combat-ward" style={center}><span>✝</span></span>}
    {impacted && plan.result !== "ward" && (
      <HitFeedback hits={plan.hits ?? []} victims={plan.victims} subspaceCells={plan.subspaceCells} />
    )}
  </>;
}

function StealthVisibilityEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const pieces = plan.stealthPieces ?? (plan.actor ? [plan.actor] : []);
  if (!pieces.length) return null;
  const isReveal = plan.kind === "stealth_reveal";
  const progress = clamp(elapsed / Math.max(1, plan.duration));
  const eased = smooth(progress);
  const scale = isReveal ? 0.65 + 0.35 * eased : 1 - 0.45 * eased;
  const opacity = isReveal ? 0.2 + 0.8 * eased : 1 - 0.9 * eased;
  return <>
    {pieces.map((piece) => (
      <span
        key={`${piece.id}-${piece.cell}`}
        className={`combat-stealth-slot ${isReveal ? "reveal" : "hide"}`}
        data-effect-id="conceal_position"
        data-stealth-transition={isReveal ? "reveal" : "hide"}
        data-piece-id={piece.id}
        data-cell={piece.cell}
        style={cellTopLeftPercent(piece.cell, plan.subspaceCells)}
      >
        <span className={`combat-stealth-ring ${isReveal ? "reveal" : "hide"}`} />
        {!plan.impactDone && (
          <span className="combat-stealth-piece" style={{ transform: `scale(${scale})`, opacity }}>
            <PieceImage pieceKey={piece.image_key ?? piece.key} owner={piece.owner} />
            <StatusBadges piece={piece} />
          </span>
        )}
      </span>
    ))}
  </>;
}

function WhirlwindEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const relocations = plan.relocations ?? [];
  const t = smooth(clamp(elapsed / Math.max(1, plan.impact)));
  return <>
    <span className="combat-whirlwind-vortex" data-effect-id="whirlwind" />
    {!plan.impactDone && relocations.map((rel, idx) => {
      const from = cellCenterPoint(rel.from, plan.subspaceCells);
      const to = cellCenterPoint(rel.to, plan.subspaceCells);
      const arc = Math.sin(t * Math.PI) * (idx % 2 === 0 ? 0.45 : -0.45);
      const x = from.x + (to.x - from.x) * t + arc;
      const y = from.y + (to.y - from.y) * t - Math.sin(t * Math.PI) * 0.25;
      return <span key={rel.piece.id} className="combat-moving-piece combat-whirlwind-piece"
        data-piece-id={rel.piece.id} data-from={rel.from} data-to={rel.to}
        style={{ left: `${(x - 0.5) * 12.5}%`, top: `${(y - 0.5) * 12.5}%` }}>
        <PieceImage pieceKey={rel.piece.image_key ?? rel.piece.key} owner={rel.piece.owner} />
        <StatusBadges piece={rel.piece} />
      </span>;
    })}
  </>;
}

function EscortEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const pulled = plan.relocations?.[0];
  if (!pulled) return null;
  const from = cellCenterPoint(pulled.from, plan.subspaceCells);
  const to = cellCenterPoint(pulled.to, plan.subspaceCells);
  const t = smooth(clamp(elapsed / Math.max(1, plan.impact)));
  const x = from.x + (to.x - from.x) * t;
  const y = from.y + (to.y - from.y) * t;
  return <>
    <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-escort-wind">
      <path className="combat-wind-stream" d={`M ${from.x} ${from.y} Q ${(from.x + to.x) / 2 + 0.3} ${(from.y + to.y) / 2 - 0.3} ${to.x} ${to.y}`} />
    </svg>
    {!plan.impactDone && <span className="combat-moving-piece combat-escort-piece"
      data-piece-id={pulled.piece.id} data-from={pulled.from} data-to={pulled.to}
      style={{ left: `${(x - 0.5) * 12.5}%`, top: `${(y - 0.5) * 12.5}%` }}>
      <span className="combat-wind-collar" />
      <PieceImage pieceKey={pulled.piece.image_key ?? pulled.piece.key} owner={pulled.piece.owner} />
      <StatusBadges piece={pulled.piece} />
    </span>}
  </>;
}

function SpaceExpansionEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const isClose = plan.kind === "space_expansion_close";
  const rel = plan.relocations?.[0];
  const returnT = smooth(clamp(elapsed / Math.max(1, plan.impact)));
  const returnPos = rel ? (() => {
    const from = cellCenterPoint(rel.from, plan.subspaceCells);
    const to = cellCenterPoint(rel.to, plan.subspaceCells);
    return {
      left: `${(from.x + (to.x - from.x) * returnT - 0.5) * 12.5}%`,
      top: `${(from.y + (to.y - from.y) * returnT - 0.5) * 12.5}%`,
    };
  })() : null;
  return <>
    <span className={`combat-subspace-wave ${isClose ? "closing" : "opening"}`} data-effect-id="space_expansion" />
    {plan.blast.map((cell) => <span key={cell}
      className={`combat-subspace-flash ${isClose ? "closing" : "opening"}`}
      data-cell={cell} style={cellTopLeftPercent(cell, plan.subspaceCells)} />)}
    {isClose && rel && returnPos && !plan.impactDone && <span className="combat-moving-piece combat-subspace-return"
      data-piece-id={rel.piece.id} data-from={rel.from} data-to={rel.to} style={returnPos}>
      <PieceImage pieceKey={rel.piece.image_key ?? rel.piece.key} owner={rel.piece.owner} />
      <StatusBadges piece={rel.piece} />
    </span>}
  </>;
}

function TimeStopEffect({ plan }: { plan: CombatPlan }) {
  const isEnd = plan.kind === "time_stop_end";
  const at = cellCenterPercent(plan.origin, plan.subspaceCells);
  return <>
    <span className={`combat-timestop-screen ${isEnd ? "ending" : "starting"}`} data-effect-id="time_stop" />
    <span className={`combat-timestop-clock ${isEnd ? "ending" : "starting"}`} style={at}>
      <span className="combat-timestop-ring" />
      <span className="combat-timestop-hand hour" />
      <span className="combat-timestop-hand minute" />
    </span>
  </>;
}

function SpaceErasureEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const erased = plan.relocations?.[0];
  if (!erased) return null;
  const from = cellCenterPoint(erased.from, plan.subspaceCells);
  const to = cellCenterPoint(erased.to, plan.subspaceCells);
  const reappeared = elapsed >= plan.impact;
  const phaseT = reappeared
    ? clamp((elapsed - plan.impact) / Math.max(1, plan.duration - plan.impact))
    : clamp(elapsed / Math.max(1, plan.impact));
  const activeCell = reappeared ? erased.to : erased.from;
  const scale = reappeared ? 0.35 + 0.65 * smooth(phaseT) : 1 - 0.75 * smooth(phaseT);
  const opacity = reappeared ? 0.25 + 0.75 * smooth(phaseT) : 1 - 0.85 * smooth(phaseT);
  return <>
    <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-erasure-rift">
      <path className="combat-erasure-void" d={`M ${from.x} ${from.y} L ${(from.x + to.x) / 2 + 0.22} ${(from.y + to.y) / 2 - 0.18} L ${to.x} ${to.y}`} />
      <line className="combat-erasure-seam" x1={from.x} y1={from.y} x2={to.x} y2={to.y} />
    </svg>
    <span className={`combat-erasure-slot ${reappeared ? "emerge" : "collapse"}`}
      data-piece-id={erased.piece.id} data-cell={activeCell}
      style={cellTopLeftPercent(activeCell, plan.subspaceCells)}>
      <span className="combat-erasure-slash" />
      <span className="combat-erasure-piece" style={{ transform: `scale(${scale})`, opacity }}>
        <PieceImage pieceKey={erased.piece.image_key ?? erased.piece.key} owner={erased.piece.owner} />
        <StatusBadges piece={erased.piece} />
      </span>
    </span>
  </>;
}

function AnnihilationEffect({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const erased = elapsed >= plan.impact;
  return <>
    {plan.blast.map((cell) => <span key={cell}
      className={`combat-annihilation-cell${erased ? " detonated" : ""}`}
      data-cell={cell} style={cellTopLeftPercent(cell, plan.subspaceCells)} />)}
    <span className="combat-annihilation-pulse" style={cellCenterPercent(plan.origin, plan.subspaceCells)} />
    {erased && (plan.victims ?? []).map((victim) => <span key={victim.id}
      className="combat-annihilation-victim" data-erased-piece={victim.id} data-cell={victim.cell}
      style={cellTopLeftPercent(victim.cell, plan.subspaceCells)}>
      <PieceImage pieceKey={victim.image_key ?? victim.key} owner={victim.owner} />
      <span className="combat-erasure-badge">소멸</span>
    </span>)}
  </>;
}

export function FloorOneEffects({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  switch (plan.kind) {
    case "position_shift":
      return <PositionShiftEffect plan={plan} elapsed={elapsed} />;
    case "unequal_exchange":
      return <UnequalExchangeEffect plan={plan} elapsed={elapsed} />;
    case "vampirism":
      return <VampirismEffect plan={plan} elapsed={elapsed} />;
    case "concealed_impact":
    case "concealed_shift":
      return <ConcealedEffect plan={plan} elapsed={elapsed} />;
    case "stealth_reveal":
    case "stealth_hide":
      return <StealthVisibilityEffect plan={plan} elapsed={elapsed} />;
    case "whirlwind":
      return <WhirlwindEffect plan={plan} elapsed={elapsed} />;
    case "escort":
      return <EscortEffect plan={plan} elapsed={elapsed} />;
    case "space_expansion_open":
    case "space_expansion_close":
      return <SpaceExpansionEffect plan={plan} elapsed={elapsed} />;
    case "time_stop_start":
    case "time_stop_end":
      return <TimeStopEffect plan={plan} />;
    case "space_erasure":
      return <SpaceErasureEffect plan={plan} elapsed={elapsed} />;
    case "annihilation":
      return <AnnihilationEffect plan={plan} elapsed={elapsed} />;
    default:
      return null;
  }
}
