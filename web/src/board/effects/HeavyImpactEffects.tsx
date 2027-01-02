import type { Piece } from "../../types";
import { PieceImage } from "../../PieceImage";
import { StatusBadges } from "../StatusBadges";
import { computeCombatBoardShake, type CombatPlan } from "../../game/combatPlan";
export { computeCombatBoardShake };
import { cellCenterPoint, cellTopLeftPercent, type SubspaceCellCoord } from "../boardCoords";

const clamp = (value: number) => Math.max(0, Math.min(1, value));
const clampCoord = (value: number, min = 4, max = 96) => Math.max(min, Math.min(max, value));

function normalize(dx: number, dy: number, fallback: { x: number; y: number } = { x: 0, y: -1 }) {
  const len = Math.hypot(dx, dy);
  return len > 1e-6 ? { x: dx / len, y: dy / len } : fallback;
}

const EXIT_SPARKS = [
  { angleOffset: -44, speed: 30, len: 13 },
  { angleOffset: -26, speed: 36, len: 15 },
  { angleOffset: -11, speed: 41, len: 16 },
  { angleOffset: 0, speed: 44, len: 18 },
  { angleOffset: 13, speed: 39, len: 15 },
  { angleOffset: 29, speed: 35, len: 14 },
  { angleOffset: 46, speed: 29, len: 12 },
];

const BACK_SPARKS = [
  { angleOffset: 148, speed: 18, len: 8 },
  { angleOffset: -150, speed: 17, len: 8 },
];

const RADIAL_SPARKS = [
  { angle: 0, speed: 36, len: 15 },
  { angle: 45, speed: 30, len: 12 },
  { angle: 90, speed: 36, len: 15 },
  { angle: 135, speed: 30, len: 12 },
  { angle: 180, speed: 36, len: 15 },
  { angle: -135, speed: 30, len: 12 },
  { angle: -90, speed: 36, len: 15 },
  { angle: -45, speed: 30, len: 12 },
];

const EXIT_SHATTER_SHARDS = [
  { angleOffset: -52, speed: 30, spin: -210, size: 1.0, points: "-6,-4 4,-6 7,2 -2,6" },
  { angleOffset: -24, speed: 36, spin: 180, size: 1.05, points: "-7,-2 3,-5 8,3 -4,5" },
  { angleOffset: -6, speed: 38, spin: -260, size: 0.95, points: "-5,-5 6,-2 4,6 -6,3" },
  { angleOffset: 14, speed: 35, spin: 230, size: 1.0, points: "-6,-3 5,-6 6,4 -3,5" },
  { angleOffset: 36, speed: 31, spin: -190, size: 0.92, points: "-5,-4 7,-1 3,6 -5,4" },
  { angleOffset: 155, speed: 24, spin: 160, size: 0.88, points: "-5,-3 4,-5 6,3 -4,4" },
];

const RADIAL_SHATTER_SHARDS = [
  { angleOffset: -155, speed: 30, spin: -210, size: 1.0, points: "-6,-4 4,-6 7,2 -2,6" },
  { angleOffset: -92, speed: 34, spin: 190, size: 1.05, points: "-7,-2 3,-5 8,3 -4,5" },
  { angleOffset: -30, speed: 36, spin: -250, size: 0.96, points: "-5,-5 6,-2 4,6 -6,3" },
  { angleOffset: 28, speed: 35, spin: 225, size: 1.0, points: "-6,-3 5,-6 6,4 -3,5" },
  { angleOffset: 94, speed: 32, spin: -195, size: 0.94, points: "-5,-4 7,-1 3,6 -5,4" },
  { angleOffset: 152, speed: 29, spin: 170, size: 0.9, points: "-5,-3 4,-5 6,3 -4,4" },
];

const RESIDUAL_SMOKE = [
  { ox: -10, oy: -6, driftX: 4, driftY: -9, r0: 9, r1: 16 },
  { ox: 8, oy: 4, driftX: 7, driftY: -7, r0: 8, r1: 15 },
  { ox: 0, oy: -2, driftX: -5, driftY: -11, r0: 10, r1: 18 },
];

export type HeavyImpactVariant = "penetration" | "blast_center" | "blast_crater" | "blast_arm";

export function WaitingPiece({
  piece,
  cell,
  subspaceCells,
  className = "combat-penetrating-waiting-piece",
}: {
  piece: Piece;
  cell: number;
  subspaceCells?: SubspaceCellCoord[];
  className?: string;
}) {
  return (
    <span
      className={className}
      data-piece-id={piece.id}
      data-cell={cell}
      style={cellTopLeftPercent(cell, subspaceCells)}
    >
      <PieceImage pieceKey={piece.image_key ?? piece.key} owner={piece.owner} />
      <StatusBadges piece={piece} />
    </span>
  );
}

export function HeavyCellImpact({
  cell,
  result,
  variant,
  age,
  explosionMs,
  shatterMs,
  scorchMs,
  hitstopMs,
  dir,
  piece,
  subspaceCells,
  rayIndex,
  extraClassName = "combat-penetrating-cell-impact",
}: {
  cell: number;
  result: CombatPlan["result"];
  variant: HeavyImpactVariant;
  age: number;
  explosionMs: number;
  shatterMs: number;
  scorchMs: number;
  hitstopMs: number;
  dir: { x: number; y: number };
  piece?: Piece;
  subspaceCells?: SubspaceCellCoord[];
  rayIndex?: number;
  extraClassName?: string;
}) {
  const maxDuration = result === "hit" ? scorchMs : explosionMs;
  if (age < 0 || age > maxDuration) return null;
  if (result === "ward") {
    return (
      <div
        className={extraClassName}
        data-cell={cell}
        data-result="ward"
        data-variant={variant}
        data-ray={rayIndex}
        style={cellTopLeftPercent(cell, subspaceCells)}
      >
        <span className="combat-ward" style={{ left: "50%", top: "50%", width: "78%", height: "78%" }} aria-hidden="true">
          <span>✝</span>
        </span>
      </div>
    );
  }

  const pos = cellTopLeftPercent(cell, subspaceCells);

  if (result === "miss") {
    const t = clamp(age / Math.max(1, explosionMs));
    const fade = 1 - t;
    const puffR = 14 + t * 24;
    return (
      <div
        className={extraClassName}
        data-cell={cell}
        data-result="miss"
        data-variant={variant}
        data-ray={rayIndex}
        style={pos}
      >
        <svg viewBox="0 0 100 100" className="combat-penetrating-cell-svg">
          <circle
            className="combat-penetrating-miss-puff"
            cx="50"
            cy="50"
            r={Math.min(44, puffR)}
            style={{ opacity: fade * 0.85 }}
          />
          {[-45, 0, 45, 135].map((deg) => {
            const rad = deg * Math.PI / 180;
            const r1 = 10 + t * 22;
            const r2 = Math.min(44, r1 + 9 * (1 - 0.3 * t));
            return (
              <line
                key={deg}
                className="combat-penetrating-miss-spark"
                x1={50 + Math.cos(rad) * r1}
                y1={50 + Math.sin(rad) * r1}
                x2={50 + Math.cos(rad) * r2}
                y2={50 + Math.sin(rad) * r2}
                style={{ opacity: fade }}
              />
            );
          })}
        </svg>
      </div>
    );
  }

  const isDirectional = variant === "penetration" || variant === "blast_arm";
  const isCrater = variant === "blast_crater";
  const isArm = variant === "blast_arm";

  const inHitstop = hitstopMs > 0 && age < hitstopMs;
  const effAge = Math.max(0, age - hitstopMs);
  const exitAngleDeg = Math.atan2(dir.y, dir.x) * 180 / Math.PI;

  // 1) Pure-white hit flash + knockback / vertical slam squash
  const flashDur = hitstopMs > 0 ? hitstopMs + 28 : 44;
  const showPieceFlash = Boolean(piece && age < flashDur);
  const kbRamp = inHitstop ? 1 : clamp(age / 24);
  const kbPx = 6.5 * kbRamp;
  const squashX = 1 - 0.16 * kbRamp;
  const stretchY = 1 + 0.12 * kbRamp;
  const pieceTransform = isCrater
    ? `translateY(${(5 * kbRamp).toFixed(1)}px) scaleX(${(1 + 0.18 * kbRamp).toFixed(3)}) scaleY(${(1 - 0.24 * kbRamp).toFixed(3)})`
    : `translate(${(dir.x * kbPx).toFixed(1)}px, ${(dir.y * kbPx).toFixed(1)}px) rotate(${exitAngleDeg.toFixed(1)}deg) scaleX(${squashX.toFixed(3)}) scaleY(${stretchY.toFixed(3)}) rotate(${(-exitAngleDeg).toFixed(1)}deg)`;

  // 2) Piece shatter into 6 dark shards strictly inside cell boundary
  const showShatter = Boolean(piece && age >= flashDur && age <= shatterMs);
  const shatterT = clamp((age - flashDur) / Math.max(1, shatterMs - flashDur));
  const shardOriginX = isDirectional ? 50 + dir.x * 6 : 50;
  const shardOriginY = isDirectional ? 50 + dir.y * 6 : 50;
  const shards = isDirectional ? EXIT_SHATTER_SHARDS : RADIAL_SHATTER_SHARDS;

  // 3) Floor scorch + drifting residual smoke
  const showScorch = effAge >= 30 && age <= scorchMs;
  const scorchFadeIn = clamp((effAge - 30) / 90);
  const scorchFadeOut = 1 - Math.pow(clamp((age - 150) / Math.max(1, scorchMs - 150)), 1.25);
  const scorchAlphaScale = isArm ? 0.72 : 1.0;
  const scorchOpacity = scorchFadeIn * scorchFadeOut * scorchAlphaScale;
  const scorchOffset = isDirectional ? 5 : 0;
  const scorchX = clampCoord(50 + dir.x * scorchOffset, 22, 78);
  const scorchY = clampCoord(50 + dir.y * scorchOffset, 22, 78);
  const scorchRx = isCrater ? 33 : isArm ? 26 : 29;
  const scorchRy = isCrater ? 31 : isArm ? 22 : 22;

  // 4) High-contrast explosion (held at peak during hitstop)
  const expT = clamp(effAge / Math.max(1, explosionMs));
  const showExplosion = inHitstop || effAge < explosionMs;

  // Outer dark smoke ring for strong contrast against light beige squares
  const smokeRingT = inHitstop ? 0 : clamp(expT / 0.85);
  const smokeRingR = Math.min(43, (isCrater ? 18 : 16) + Math.pow(smokeRingT, 0.55) * (isCrater ? 25 : 27));
  const smokeRingWidth = (isCrater ? 12.5 : 11) - 8 * smokeRingT;
  const smokeRingOpacity = inHitstop ? 0.85 : (smokeRingT < 1 ? 0.9 * (1 - Math.pow(smokeRingT, 1.45)) : 0);

  // Directional exit flame wedges (penetration / arm) or orthogonal cross flare tongues (center / crater)
  const showFlame = inHitstop || effAge < 155;
  const flameT = inHitstop ? 0.25 : clamp(effAge / 155);
  const flameOpacity = inHitstop ? 0.95 : 1 - Math.pow(flameT, 1.3);
  const flameReach = Math.min(45, 18 + flameT * 27);

  // High-luminance core: white -> yellow -> orange
  const showCore = inHitstop || effAge < 145;
  const coreT = inHitstop ? 0 : clamp(effAge / 145);
  const peakCore = isCrater ? 33 : 30;
  const baseCore = isCrater ? 26 : 24;
  const coreR = inHitstop
    ? baseCore
    : coreT < 0.28
      ? baseCore + (coreT / 0.28) * (peakCore - baseCore)
      : peakCore * (1 - (coreT - 0.28) / 0.72);
  const coreOpacity = inHitstop ? 1 : 1 - Math.pow(coreT, 1.35);

  return (
    <div
      className={extraClassName}
      data-cell={cell}
      data-result="hit"
      data-variant={variant}
      data-ray={rayIndex}
      style={pos}
    >
      <svg viewBox="0 0 100 100" className="combat-penetrating-cell-svg">
        {/* Floor scorch & drifting residual smoke */}
        {showScorch && scorchOpacity > 0.01 && (
          <g className="combat-penetrating-scorch-group" style={{ opacity: scorchOpacity }}>
            {isCrater && (
              <circle
                className="combat-blast-crater-ring"
                cx="50"
                cy="50"
                r="34"
              />
            )}
            <ellipse
              className="combat-penetrating-scorch"
              cx={scorchX}
              cy={scorchY}
              rx={scorchRx}
              ry={scorchRy}
              transform={isDirectional ? `rotate(${exitAngleDeg.toFixed(1)} ${scorchX.toFixed(1)} ${scorchY.toFixed(1)})` : undefined}
            />
            <ellipse
              className="combat-penetrating-scorch-core"
              cx={scorchX}
              cy={scorchY}
              rx={isCrater ? 19 : isArm ? 12 : 15}
              ry={isCrater ? 18 : isArm ? 10 : 11}
              transform={isDirectional ? `rotate(${exitAngleDeg.toFixed(1)} ${scorchX.toFixed(1)} ${scorchY.toFixed(1)})` : undefined}
            />
            {RESIDUAL_SMOKE.map((wisp, idx) => {
              const driftT = clamp(age / Math.max(1, scorchMs));
              const cx = clampCoord(scorchX + wisp.ox + (wisp.driftX + dir.x * (isDirectional ? 5 : 1)) * driftT, 14, 86);
              const cy = clampCoord(scorchY + wisp.oy + (wisp.driftY + dir.y * (isDirectional ? 5 : 1)) * driftT, 14, 86);
              const r = wisp.r0 + (wisp.r1 - wisp.r0) * driftT;
              return (
                <circle
                  key={idx}
                  className="combat-penetrating-residual-smoke"
                  cx={cx}
                  cy={cy}
                  r={Math.min(18, r)}
                />
              );
            })}
          </g>
        )}
      </svg>

      {/* Pure-white hit flash + knockback / vertical slam squash */}
      {showPieceFlash && piece && (
        <span
          className="combat-penetrating-hit-piece"
          style={{
            transform: pieceTransform,
            filter: "brightness(0) invert(1) drop-shadow(0 0 3px #ffffff)",
          }}
        >
          <PieceImage pieceKey={piece.image_key ?? piece.key} owner={piece.owner} />
        </span>
      )}

      <svg viewBox="0 0 100 100" className="combat-penetrating-cell-svg">
        {/* High-contrast dark smoke halo + ring (drawn before shards so shards stay crisp) */}
        {showExplosion && smokeRingOpacity > 0.01 && (
          <g style={{ opacity: smokeRingOpacity }}>
            <circle
              className="combat-penetrating-smoke-halo"
              cx="50"
              cy="50"
              r={Math.min(43, smokeRingR * 0.92)}
            />
            <circle
              className="combat-penetrating-smoke-ring"
              cx="50"
              cy="50"
              r={smokeRingR}
              style={{ strokeWidth: smokeRingWidth.toFixed(1) }}
            />
          </g>
        )}

        {/* Flame wedges: asymmetric exit cone or 4 orthogonal flare tongues */}
        {showExplosion && showFlame && flameOpacity > 0.01 && (
          <g style={{ opacity: flameOpacity }}>
            {isDirectional
              ? [-22, 0, 22].map((offsetDeg, idx) => {
                  const width = idx === 1 ? 8.5 : 5.5;
                  const reach = idx === 1 ? flameReach : Math.min(42, flameReach * 0.84);
                  return (
                    <polygon
                      key={offsetDeg}
                      className="combat-penetrating-exit-flame"
                      points={`8,${(-width).toFixed(1)} ${reach.toFixed(1)},0 8,${width.toFixed(1)}`}
                      transform={`translate(50 50) rotate(${(exitAngleDeg + offsetDeg).toFixed(1)})`}
                    />
                  );
                })
              : [0, 90, 180, -90].map((deg) => (
                  <polygon
                    key={deg}
                    className="combat-penetrating-exit-flame"
                    points={`10,-7.5 ${Math.min(44, flameReach).toFixed(1)},0 10,7.5`}
                    transform={`translate(50 50) rotate(${deg})`}
                  />
                ))}
          </g>
        )}

        {/* Sparks: exit spalling cone or radial burst */}
        {showExplosion && !inHitstop && (
          <g style={{ opacity: 1 - Math.pow(expT, 1.3) }}>
            {isDirectional ? (
              <>
                {EXIT_SPARKS.map((spark, idx) => {
                  const rad = (exitAngleDeg + spark.angleOffset) * Math.PI / 180;
                  const dist = 10 + Math.pow(expT, 0.6) * spark.speed;
                  const tip = Math.min(46, dist + spark.len * (1 - 0.45 * expT));
                  const tail = Math.min(tip, dist);
                  if (tip <= tail + 0.5) return null;
                  return (
                    <line
                      key={`exit-${idx}`}
                      className="combat-penetrating-spark"
                      x1={clampCoord(50 + Math.cos(rad) * tail)}
                      y1={clampCoord(50 + Math.sin(rad) * tail)}
                      x2={clampCoord(50 + Math.cos(rad) * tip)}
                      y2={clampCoord(50 + Math.sin(rad) * tip)}
                    />
                  );
                })}
                {BACK_SPARKS.map((spark, idx) => {
                  const rad = (exitAngleDeg + spark.angleOffset) * Math.PI / 180;
                  const dist = 8 + Math.pow(expT, 0.65) * spark.speed;
                  const tip = Math.min(28, dist + spark.len * (1 - 0.5 * expT));
                  const tail = Math.min(tip, dist);
                  if (tip <= tail + 0.5) return null;
                  return (
                    <line
                      key={`back-${idx}`}
                      className="combat-penetrating-spark"
                      x1={clampCoord(50 + Math.cos(rad) * tail)}
                      y1={clampCoord(50 + Math.sin(rad) * tail)}
                      x2={clampCoord(50 + Math.cos(rad) * tip)}
                      y2={clampCoord(50 + Math.sin(rad) * tip)}
                      style={{ strokeWidth: 2.8 }}
                    />
                  );
                })}
              </>
            ) : (
              RADIAL_SPARKS.map((spark, idx) => {
                const rad = spark.angle * Math.PI / 180;
                const dist = 10 + Math.pow(expT, 0.6) * spark.speed;
                const tip = Math.min(46, dist + spark.len * (1 - 0.45 * expT));
                const tail = Math.min(tip, dist);
                if (tip <= tail + 0.5) return null;
                return (
                  <line
                    key={`radial-${idx}`}
                    className="combat-penetrating-spark"
                    x1={clampCoord(50 + Math.cos(rad) * tail)}
                    y1={clampCoord(50 + Math.sin(rad) * tail)}
                    x2={clampCoord(50 + Math.cos(rad) * tip)}
                    y2={clampCoord(50 + Math.sin(rad) * tip)}
                  />
                );
              })
            )}
          </g>
        )}

        {/* High-luminance core: white -> yellow -> orange */}
        {showCore && coreR > 0.5 && coreOpacity > 0.01 && (
          <g style={{ opacity: coreOpacity }}>
            <circle
              className="combat-penetrating-core-flare"
              cx="50"
              cy="50"
              r={Math.min(35, coreR * 1.18)}
            />
            <circle
              className="combat-penetrating-core-yellow"
              cx="50"
              cy="50"
              r={Math.min(31, coreR * 0.98)}
            />
            <circle
              className="combat-penetrating-core-flash"
              cx="50"
              cy="50"
              r={Math.min(25, coreR * (inHitstop ? 0.92 : Math.max(0.2, 0.85 - coreT * 0.55)))}
            />
          </g>
        )}

        {/* Piece shatter: 6 dark shards scattering strictly inside cell, on top of smoke */}
        {showShatter && (
          <g className="combat-penetrating-shatter" style={{ opacity: 1 - Math.pow(shatterT, 1.3) }}>
            {shards.map((shard, idx) => {
              const rad = (exitAngleDeg + shard.angleOffset) * Math.PI / 180;
              const dist = Math.pow(shatterT, 0.72) * shard.speed;
              const sx = clampCoord(shardOriginX + Math.cos(rad) * dist, 8, 92);
              const sy = clampCoord(shardOriginY + Math.sin(rad) * dist, 8, 92);
              const rot = shard.spin * shatterT;
              const sc = shard.size * (1 - 0.35 * shatterT);
              const strokeOpacity = shatterT < 0.35 ? 1 - shatterT / 0.35 : 0;
              return (
                <polygon
                  key={idx}
                  className="combat-penetrating-shard"
                  points={shard.points}
                  transform={`translate(${sx.toFixed(1)} ${sy.toFixed(1)}) rotate(${rot.toFixed(1)}) scale(${sc.toFixed(2)})`}
                  style={{ strokeOpacity: strokeOpacity.toFixed(2), strokeWidth: 1.4 }}
                />
              );
            })}
          </g>
        )}
      </svg>
    </div>
  );
}

function PenetratingBolt({
  from,
  to,
  elapsed,
  startMs,
  endMs,
  tailFadeMs,
  isFragment,
  rayIndex,
}: {
  from: { x: number; y: number };
  to: { x: number; y: number };
  elapsed: number;
  startMs: number;
  endMs: number;
  tailFadeMs: number;
  isFragment?: boolean;
  rayIndex?: number;
}) {
  if (elapsed < startMs || elapsed > endMs + tailFadeMs) return null;
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const totalLen = Math.hypot(dx, dy);
  if (totalLen < 1e-4) return null;

  const flightSpan = Math.max(1, endMs - startMs);
  const progress = clamp((elapsed - startMs) / flightSpan);
  const headDist = totalLen * progress;
  const inFlight = elapsed <= endMs;
  const fade = inFlight ? 1 : 1 - clamp((elapsed - endMs) / Math.max(1, tailFadeMs));
  if (fade <= 0.01) return null;

  const ux = dx / totalLen;
  const uy = dy / totalLen;
  const angleDeg = Math.atan2(uy, ux) * 180 / Math.PI;
  const boltLen = Math.min(isFragment ? 0.4 : 0.48, Math.max(0.08, headDist));
  const afterimageLen = Math.min(isFragment ? 0.56 : 0.7, Math.max(0.1, headDist));

  const headX = from.x + ux * headDist;
  const headY = from.y + uy * headDist;
  const halfGlow = isFragment ? 0.062 : 0.076;
  const halfBody = isFragment ? 0.036 : 0.045;
  const halfCore = isFragment ? 0.016 : 0.021;
  const halfTail = isFragment ? 0.02 : 0.026;

  return (
    <g
      className={`combat-penetrating-bolt${isFragment ? " is-fragment" : ""}`}
      data-ray={rayIndex}
      data-fragment={isFragment ? "true" : "false"}
      transform={`translate(${headX} ${headY}) rotate(${angleDeg})`}
      style={{ opacity: fade }}
    >
      <polygon
        className="combat-penetrating-afterimage"
        points={`${-afterimageLen},0 ${-boltLen * 0.25},${-halfTail} 0,0 ${-boltLen * 0.25},${halfTail}`}
        style={{ opacity: inFlight ? 0.58 : 0.45 * fade }}
      />
      {inFlight && (
        <>
          <rect
            className="combat-penetrating-bolt-glow"
            x={-boltLen}
            y={-halfGlow}
            width={boltLen + 0.04}
            height={halfGlow * 2}
            rx={halfGlow}
          />
          <rect
            className="combat-penetrating-bolt-body"
            x={-boltLen * 0.94}
            y={-halfBody}
            width={boltLen * 0.94 + 0.02}
            height={halfBody * 2}
            rx={halfBody}
          />
          <rect
            className="combat-penetrating-bolt-core"
            x={-boltLen * 0.84}
            y={-halfCore}
            width={boltLen * 0.84 + 0.01}
            height={halfCore * 2}
            rx={halfCore}
          />
        </>
      )}
    </g>
  );
}

export function PenetratingShotEffects({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const data = plan.penetration;
  if (!data) return null;
  const origin = cellCenterPoint(plan.origin, plan.subspaceCells);
  const target = cellCenterPoint(plan.target, plan.subspaceCells);
  const dx = target.x - origin.x;
  const dy = target.y - origin.y;
  const dist = Math.hypot(dx, dy);
  const ux = dist > 1e-6 ? dx / dist : 0;
  const uy = dist > 1e-6 ? dy / dist : -1;
  const primaryDir = { x: ux, y: uy };
  const angleDeg = Math.atan2(uy, ux) * 180 / Math.PI;

  const {
    flightEndMs,
    breachAtMs,
    hitstopMs,
    rayStartMs,
    shatterMs,
    explosionMs,
    scorchMs,
    trailFadeMs,
    tailFadeMs,
    rays,
  } = data;
  const isFragmentMode = rays.length > 1;
  const muzzleAge = elapsed;

  return (
    <div className="combat-penetrating-layer">
      {/* Delayed rear victims remain visible until their ray bolt arrives */}
      {plan.impactDone && rays.flatMap((ray, rayIndex) =>
        ray.contacts
          .filter((contact) => contact.removed && contact.piece && elapsed < contact.hitAtMs)
          .map((contact) => (
            <WaitingPiece
              key={`wait-${rayIndex}-${contact.pieceId}`}
              piece={contact.piece!}
              cell={contact.cell}
              subspaceCells={plan.subspaceCells}
            />
          )),
      )}

      {/* Primary cell explosion, shatter, and floor scorch (strictly clipped to target cell) */}
      {elapsed >= breachAtMs && (
        <HeavyCellImpact
          cell={plan.target}
          result={plan.result}
          variant="penetration"
          age={elapsed - breachAtMs}
          explosionMs={explosionMs}
          shatterMs={shatterMs}
          scorchMs={scorchMs}
          hitstopMs={hitstopMs}
          dir={primaryDir}
          piece={plan.result === "hit" ? plan.victim : undefined}
          subspaceCells={plan.subspaceCells}
          extraClassName="combat-penetrating-cell-impact"
        />
      )}

      {/* Secondary / rear penetration cell explosions (identical single-cell effect per contact) */}
      {elapsed >= rayStartMs && rays.flatMap((ray, rayIndex) =>
        ray.contacts
          .filter((contact) => elapsed >= contact.hitAtMs)
          .map((contact) => {
            const cPt = cellCenterPoint(contact.cell, plan.subspaceCells);
            const cdx = cPt.x - target.x;
            const cdy = cPt.y - target.y;
            const cLen = Math.hypot(cdx, cdy);
            const contactDir = cLen > 1e-6 ? { x: cdx / cLen, y: cdy / cLen } : primaryDir;
            return (
              <HeavyCellImpact
                key={`impact-${rayIndex}-${contact.pieceId}`}
                cell={contact.cell}
                result={contact.result}
                variant="penetration"
                age={elapsed - contact.hitAtMs}
                explosionMs={explosionMs}
                shatterMs={shatterMs}
                scorchMs={scorchMs}
                hitstopMs={0}
                dir={contactDir}
                piece={contact.result === "hit" && contact.removed ? contact.piece : undefined}
                subspaceCells={plan.subspaceCells}
                rayIndex={rayIndex}
                extraClassName="combat-penetrating-cell-impact"
              />
            );
          }),
      )}

      {/* Muzzle flash + thin white slipstream line + short blaster bolts */}
      <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-penetrating-svg">
        {muzzleAge >= 0 && muzzleAge < 75 && (
          <g
            className="combat-penetrating-muzzle"
            transform={`translate(${origin.x + ux * 0.24} ${origin.y + uy * 0.24}) rotate(${angleDeg})`}
            style={{ opacity: 1 - muzzleAge / 75 }}
          >
            <path className="combat-penetrating-muzzle-flame" d="M -0.05 -0.14 L 0.18 -0.2 L 0.42 0 L 0.18 0.2 L -0.05 0.14 Z" />
            <ellipse className="combat-penetrating-muzzle-core" cx="0.1" cy="0" rx="0.16" ry="0.06" />
          </g>
        )}

        {/* Thin sharp white slipstream trail left between primary target and ray end */}
        {elapsed >= rayStartMs && rays.map((ray, rayIndex) => {
          const lastCell = ray.cells.at(-1);
          if (lastCell === undefined || elapsed > ray.endAtMs + trailFadeMs) return null;
          const endPt = cellCenterPoint(lastCell, plan.subspaceCells);
          const progress = clamp((elapsed - ray.startAtMs) / Math.max(1, ray.endAtMs - ray.startAtMs));
          const tipX = target.x + (endPt.x - target.x) * progress;
          const tipY = target.y + (endPt.y - target.y) * progress;
          const fadeT = elapsed <= ray.endAtMs ? 0 : clamp((elapsed - ray.endAtMs) / Math.max(1, trailFadeMs));
          const alpha = 1 - fadeT;
          if (alpha <= 0.01) return null;
          return (
            <g key={`slip-${rayIndex}`} className="combat-penetrating-slipstream" data-ray={rayIndex}>
              <line
                className="combat-penetrating-slipstream-wake"
                x1={target.x}
                y1={target.y}
                x2={tipX}
                y2={tipY}
                style={{
                  strokeWidth: (0.085 * (1 - 0.85 * fadeT)).toFixed(4),
                  opacity: (0.5 * alpha).toFixed(3),
                }}
              />
              <line
                className="combat-penetrating-slipstream-core"
                x1={target.x}
                y1={target.y}
                x2={tipX}
                y2={tipY}
                style={{
                  strokeWidth: (0.042 * (1 - 0.85 * fadeT)).toFixed(4),
                  opacity: (0.98 * alpha).toFixed(3),
                }}
              />
            </g>
          );
        })}

        <PenetratingBolt
          from={origin}
          to={target}
          elapsed={elapsed}
          startMs={0}
          endMs={flightEndMs}
          tailFadeMs={tailFadeMs}
        />

        {elapsed >= rayStartMs && rays.map((ray, rayIndex) => {
          const lastCell = ray.cells.at(-1);
          if (lastCell === undefined) return null;
          const endPt = cellCenterPoint(lastCell, plan.subspaceCells);
          return (
            <PenetratingBolt
              key={`ray-bolt-${rayIndex}`}
              from={target}
              to={endPt}
              elapsed={elapsed}
              startMs={ray.startAtMs}
              endMs={ray.endAtMs}
              tailFadeMs={tailFadeMs}
              isFragment={isFragmentMode}
              rayIndex={rayIndex}
            />
          );
        })}
      </svg>
    </div>
  );
}

export function BlastShotEffects({ plan, elapsed }: { plan: CombatPlan; elapsed: number }) {
  const data = plan.blastShot;
  if (!data) return null;
  const origin = cellCenterPoint(plan.origin, plan.subspaceCells);
  const target = cellCenterPoint(plan.target, plan.subspaceCells);
  const dx = target.x - origin.x;
  const dy = target.y - origin.y;
  const dist = Math.hypot(dx, dy);
  const primaryDir = normalize(dx, dy);
  const perp = { x: -primaryDir.y, y: primaryDir.x };
  const angleDeg = Math.atan2(primaryDir.y, primaryDir.x) * 180 / Math.PI;

  const {
    mode,
    firstHitAtMs,
    centerHitAtMs,
    shell2LaunchMs,
    hitstopMs,
    crossAtMs,
    shatterMs,
    explosionMs,
    scorchMs,
    armCells,
  } = data;

  const isArc = mode === "arc" || mode === "double_arc";
  const isDoubleArc = mode === "double_arc";
  const showCrossPulse = plan.result === "hit" && armCells.length > 0 && elapsed >= crossAtMs - 30 && elapsed < crossAtMs + 60;
  const crossPulseT = clamp((elapsed - (crossAtMs - 30)) / 90);

  return (
    <div className="combat-blast-layer">
      {/* Delayed arm victims remain visible until the cross blast arrives */}
      {plan.impactDone && armCells.map((arm) =>
        arm.piece && elapsed < crossAtMs ? (
          <WaitingPiece
            key={`blast-wait-${arm.piece.id}`}
            piece={arm.piece}
            cell={arm.cell}
            subspaceCells={plan.subspaceCells}
          />
        ) : null,
      )}

      {/* Double-barrel Shell 1 pre-impact flash inside target cell before Shell 2 slam */}
      {isDoubleArc && elapsed >= firstHitAtMs && elapsed < centerHitAtMs && (plan.result === "hit" || plan.result === "miss") && (
        <div
          className="combat-blast-cell-impact"
          data-cell={plan.target}
          data-result={plan.result}
          data-preimpact="true"
          style={cellTopLeftPercent(plan.target, plan.subspaceCells)}
        >
          <svg viewBox="0 0 100 100" className="combat-penetrating-cell-svg">
            {(() => {
              const pt = clamp((elapsed - firstHitAtMs) / Math.max(1, centerHitAtMs - firstHitAtMs));
              if (plan.result === "miss") {
                return (
                  <circle
                    className="combat-penetrating-miss-puff"
                    cx="50"
                    cy="50"
                    r={12 + pt * 18}
                    style={{ opacity: 0.75 * (1 - pt) }}
                  />
                );
              }
              return (
                <g style={{ opacity: 0.95 - pt * 0.25 }}>
                  <circle className="combat-penetrating-smoke-halo" cx="50" cy="50" r={Math.min(40, 22 + pt * 16)} />
                  <circle className="combat-penetrating-core-flare" cx="50" cy="50" r={Math.min(32, 18 + pt * 12)} />
                  <circle className="combat-penetrating-core-yellow" cx="50" cy="50" r={Math.min(26, 14 + pt * 10)} />
                  <circle className="combat-penetrating-core-flash" cx="50" cy="50" r={Math.min(18, 10 + pt * 8)} />
                </g>
              );
            })()}
          </svg>
        </div>
      )}

      {/* Center cell impact (strictly clipped inside target cell) */}
      {elapsed >= centerHitAtMs && (
        <HeavyCellImpact
          cell={plan.target}
          result={plan.result}
          variant={isArc ? "blast_crater" : "blast_center"}
          age={elapsed - centerHitAtMs}
          explosionMs={explosionMs}
          shatterMs={shatterMs}
          scorchMs={scorchMs}
          hitstopMs={hitstopMs}
          dir={primaryDir}
          piece={plan.result === "hit" ? plan.victim : undefined}
          subspaceCells={plan.subspaceCells}
          extraClassName="combat-blast-cell-impact"
        />
      )}

      {/* Orthogonal arm cell impacts (strictly clipped to each valid in-bounds arm cell) */}
      {plan.result === "hit" && elapsed >= crossAtMs && armCells.map((arm) => (
        <HeavyCellImpact
          key={`blast-arm-${arm.cell}`}
          cell={arm.cell}
          result={arm.warded ? "ward" : "hit"}
          variant="blast_arm"
          age={elapsed - crossAtMs}
          explosionMs={explosionMs}
          shatterMs={shatterMs}
          scorchMs={scorchMs}
          hitstopMs={0}
          dir={arm.dir}
          piece={arm.piece}
          subspaceCells={plan.subspaceCells}
          extraClassName="combat-blast-cell-impact"
        />
      ))}

      {/* Board-level projectiles, muzzle flashes & brief cross shockwave connectors */}
      <svg viewBox="0 0 8 8" preserveAspectRatio="none" className="combat-projectiles combat-blast-svg">
        {!isArc && (
          <>
            {elapsed >= 0 && elapsed < 80 && (
              <g
                className="combat-penetrating-muzzle"
                transform={`translate(${origin.x + primaryDir.x * 0.24} ${origin.y + primaryDir.y * 0.24}) rotate(${angleDeg})`}
                style={{ opacity: 1 - elapsed / 80 }}
              >
                <path className="combat-penetrating-muzzle-flame" d="M -0.05 -0.17 L 0.2 -0.24 L 0.48 0 L 0.2 0.24 L -0.05 0.17 Z" />
                <ellipse className="combat-penetrating-muzzle-core" cx="0.11" cy="0" rx="0.18" ry="0.075" />
              </g>
            )}
            {elapsed >= 0 && elapsed <= centerHitAtMs + 45 && (() => {
              const t = clamp(elapsed / Math.max(1, centerHitAtMs));
              const inFlight = elapsed <= centerHitAtMs;
              const fade = inFlight ? 1 : 1 - clamp((elapsed - centerHitAtMs) / 45);
              const headX = origin.x + dx * t;
              const headY = origin.y + dy * t;
              const shellLen = Math.min(0.36, Math.max(0.1, dist * t));
              const smokeLen = Math.min(0.68, Math.max(0.14, dist * t));
              return (
                <g
                  className="combat-he-shell"
                  transform={`translate(${headX} ${headY}) rotate(${angleDeg})`}
                  style={{ opacity: fade }}
                >
                  <line
                    className="combat-he-smoke-tail"
                    x1={-smokeLen}
                    y1="0"
                    x2={-shellLen * 0.4}
                    y2="0"
                  />
                  {inFlight && (
                    <>
                      <ellipse className="combat-he-shell-glow" cx={-shellLen * 0.42} cy="0" rx={shellLen * 0.62} ry="0.115" />
                      <rect className="combat-he-shell-body" x={-shellLen} y="-0.068" width={shellLen} height="0.136" rx="0.068" />
                      <ellipse className="combat-he-shell-core" cx={-shellLen * 0.25} cy="0" rx={Math.max(0.05, shellLen * 0.3)} ry="0.036" />
                    </>
                  )}
                </g>
              );
            })()}
          </>
        )}

        {isArc && (
          <>
            {(isDoubleArc ? [0, 1] : [0]).map((barrelIdx) => {
              const launchAt = isDoubleArc ? (barrelIdx === 0 ? 0 : shell2LaunchMs) : 0;
              const landAt = isDoubleArc ? (barrelIdx === 0 ? firstHitAtMs : centerHitAtMs) : centerHitAtMs;
              const side = isDoubleArc ? (barrelIdx === 0 ? -1 : 1) : 0;
              const muzzleAge = elapsed - launchAt;
              const muzzleX = origin.x + primaryDir.x * 0.22 + perp.x * (0.11 * side);
              const muzzleY = origin.y + primaryDir.y * 0.22 + perp.y * (0.11 * side);

              const arcHeight = Math.min(1.65, 0.9 + dist * 0.16);
              const posAt = (u: number) => {
                const lat = (0.1 * (1 - u) + 0.03 * u) * side;
                const lx = origin.x + dx * u + perp.x * lat;
                const ly = origin.y + dy * u + perp.y * lat;
                return { x: lx, y: ly - 4 * arcHeight * u * (1 - u), lx, ly };
              };

              const inFlight = elapsed >= launchAt && elapsed <= landAt;
              const u = clamp((elapsed - launchAt) / Math.max(1, landAt - launchAt));
              const pt = posAt(u);
              const prev = posAt(Math.max(0, u - 0.04));
              const shellAngle = Math.atan2(pt.y - prev.y, pt.x - prev.x) * 180 / Math.PI;
              const trailPoints = [0.16, 0.11, 0.06, 0.02, 0]
                .map((back) => posAt(Math.max(0, u - back)))
                .map((p, i) => `${i === 0 ? "M" : "L"} ${p.x.toFixed(3)} ${p.y.toFixed(3)}`)
                .join(" ");
              const shadowScale = 1 - 0.45 * (4 * u * (1 - u));

              return (
                <g key={`barrel-${barrelIdx}`}>
                  {muzzleAge >= 0 && muzzleAge < 75 && (
                    <g
                      className="combat-penetrating-muzzle"
                      transform={`translate(${muzzleX} ${muzzleY}) rotate(${angleDeg})`}
                      style={{ opacity: 1 - muzzleAge / 75 }}
                    >
                      <path className="combat-penetrating-muzzle-flame" d="M -0.04 -0.12 L 0.16 -0.18 L 0.36 0 L 0.16 0.18 L -0.04 0.12 Z" />
                      <ellipse className="combat-penetrating-muzzle-core" cx="0.09" cy="0" rx="0.14" ry="0.055" />
                    </g>
                  )}
                  {inFlight && (
                    <>
                      <ellipse
                        className="combat-arc-shadow"
                        cx={pt.lx}
                        cy={pt.ly}
                        rx={0.14 * shadowScale}
                        ry={0.07 * shadowScale}
                      />
                      <path className="combat-arc-smoke-trail" d={trailPoints} />
                      <g
                        className="combat-arc-shell"
                        data-shell={barrelIdx}
                        transform={`translate(${pt.x} ${pt.y}) rotate(${shellAngle})`}
                      >
                        <rect className="combat-arc-shell-body" x="-0.2" y="-0.062" width="0.24" height="0.124" rx="0.062" />
                        <ellipse className="combat-arc-shell-core" cx="-0.04" cy="0" rx="0.08" ry="0.032" />
                      </g>
                    </>
                  )}
                </g>
              );
            })}
          </>
        )}

        {/* Brief cross shockwave connector (strictly along valid orthogonal arms, never diagonals) */}
        {showCrossPulse && armCells.map((arm) => (
          <line
            key={`pulse-${arm.cell}`}
            className="combat-blast-cross-pulse"
            x1={target.x}
            y1={target.y}
            x2={target.x + arm.dir.x * (0.28 + 0.24 * crossPulseT)}
            y2={target.y + arm.dir.y * (0.28 + 0.24 * crossPulseT)}
            style={{ opacity: 0.9 * (1 - crossPulseT) }}
          />
        ))}
      </svg>
    </div>
  );
}
