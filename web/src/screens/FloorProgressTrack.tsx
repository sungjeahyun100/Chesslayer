import { PieceImage } from "../PieceImage";

export type EndKind = "victory" | "defeat" | "abandoned";

function CrownIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" className="floor-node-icon">
      <path
        d="M3 18L2 8l5.5 4.2L12 5l4.5 7.2L22 8l-1 10H3zm1 2h16v2H4v-2z"
        fill="currentColor"
      />
    </svg>
  );
}

function MidBossIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" className="floor-node-icon">
      <path
        d="M12 2.5L20 7v6c0 4.6-3.4 7.7-8 8.9-4.6-1.2-8-4.3-8-8.9V7l8-4.5z"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinejoin="round"
      />
      <path d="M12 7l3 5-3 5-3-5 3-5z" fill="currentColor" />
    </svg>
  );
}

function DefeatIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" className="floor-arrival-icon">
      <path
        d="M6.5 6.5l11 11M17.5 6.5l-11 11"
        stroke="currentColor"
        strokeWidth="2.6"
        strokeLinecap="round"
      />
    </svg>
  );
}

function AbandonIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" className="floor-arrival-icon">
      <path
        d="M6 21V4m0 1q3.5-2.2 7-.4t6-.4v8.2q-2.8 1.6-6 .2t-7 .6"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function FloorProgressTrack({
  totalFloors = 10,
  reachedFloor,
  currentFloor,
  endKind,
  arrived,
  royalPieceKey,
  reducedMotion,
}: {
  totalFloors?: number;
  reachedFloor: number;
  currentFloor: number;
  endKind: EndKind;
  arrived: boolean;
  royalPieceKey: string;
  reducedMotion: boolean;
}) {
  const safeTotal = Math.max(2, totalFloors);
  const clampedReached = Math.max(1, Math.min(safeTotal, reachedFloor));
  const clampedCurrent = Math.max(1, Math.min(clampedReached, currentFloor));
  const floors = Array.from({ length: safeTotal }, (_, index) => index + 1);
  const span = safeTotal - 1;
  const fillPercent = ((clampedCurrent - 1) / span) * 100;
  const statusLabel =
    endKind === "victory" ? "완주" : endKind === "abandoned" ? "포기" : "패배";

  return (
    <div
      className="floor-track"
      role="group"
      aria-label={`원정 등반 기록: ${clampedReached}층 / ${safeTotal}층 (${statusLabel})`}
      data-reached-floor={clampedReached}
      data-current-floor={clampedCurrent}
      data-end-kind={endKind}
      data-arrived={arrived ? "true" : "false"}
    >
      <div className="floor-track-stage">
        <div className="floor-track-rail" aria-hidden="true">
          <div
            className={`floor-track-fill is-${endKind}`}
            style={{ width: `${fillPercent}%` }}
          />
        </div>

        <div className="floor-track-marker-lane" aria-hidden="true">
          <div
            className={`floor-track-marker ${arrived ? `is-arrived is-${endKind}` : ""}`}
            style={{ left: `${fillPercent}%` }}
          >
            <span
              key={!reducedMotion && !arrived ? clampedCurrent : "rest"}
              className={
                !reducedMotion && clampedCurrent > 1 && !arrived
                  ? "floor-track-marker-hop"
                  : "floor-track-marker-inner"
              }
            >
              <PieceImage pieceKey={royalPieceKey} owner={0} />
            </span>
          </div>
        </div>

        <ol className="floor-track-nodes">
          {floors.map((floor) => {
            const isMidBoss = floor === 5 && safeTotal >= 10;
            const isFinalBoss = floor === safeTotal;
            const isReached = floor <= clampedCurrent;
            const isCurrent = floor === clampedCurrent;
            const showArrival = arrived && floor === clampedReached;
            const nodeClasses = [
              "floor-track-node",
              isMidBoss ? "is-mid-boss" : "",
              isFinalBoss ? "is-final-boss" : "",
              isReached ? "is-reached" : "",
              isCurrent ? "is-current" : "",
              showArrival ? `is-arrival is-${endKind}` : "",
            ]
              .filter(Boolean)
              .join(" ");

            return (
              <li key={floor} className={nodeClasses} data-floor={floor}>
                {showArrival && (
                  <span
                    className={`floor-arrival-badge is-${endKind}`}
                    data-testid="floor-arrival-badge"
                  >
                    {endKind === "victory" && <CrownIcon />}
                    {endKind === "defeat" && <DefeatIcon />}
                    {endKind === "abandoned" && <AbandonIcon />}
                    <span>{statusLabel}</span>
                  </span>
                )}
                <span className="floor-node-dot" aria-hidden="true">
                  {isFinalBoss ? (
                    <CrownIcon />
                  ) : isMidBoss ? (
                    <MidBossIcon />
                  ) : (
                    <span>{floor}</span>
                  )}
                </span>
                <span className="floor-node-label">{floor}층</span>
                {isMidBoss && <span className="floor-node-sub">중간 보스</span>}
                {isFinalBoss && <span className="floor-node-sub">최종 보스</span>}
              </li>
            );
          })}
        </ol>
      </div>
    </div>
  );
}
