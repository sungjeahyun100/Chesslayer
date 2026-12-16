import { floorLabel } from "../progress";
import type { Snapshot } from "../types";

export function TurnPill({ state, rewardUpgradeOpen = false }: {
  state: Snapshot; rewardUpgradeOpen?: boolean;
}) {
  const turn = state.turn === 0;
  const restView = state.phase === "rest" || rewardUpgradeOpen;
  const timeStopped = state.phase === "combat" && state.time_stop?.frozen_owner === state.turn;
  const arbiter = state.pieces.some((piece) => piece.owner === 0 && piece.statuses.some((status) => status.id === "arbiter"));
  return (
    <div
      className={`turn-pill ${turn ? "your-turn" : ""}`}
      data-testid="turn"
    >
      {state.phase === "combat" ? (
        <>
          <i />
          {turn ? "나의 턴" : "적의 턴"}
          <small>{timeStopped && state.time_stop
            ? `시간정지 · 남은 ${state.time_stop.remaining}수 · 턴 종료만 가능`
            : state.capabilities.uses_move_rights && turn
              ? `행마권 ${state.pieces.reduce((n, p) => n + (p.stats?.move_rights ?? 0), 0)}${arbiter ? " · 행마 후 턴 종료" : " · 수동 턴 종료"}`
              : state.capabilities.uses_mana_movement && turn ? (arbiter ? "행마 후 턴 종료" : "수동 턴 종료")
              : `${state.actions_left}회 행동`}</small>
        </>
      ) : restView ? (
        rewardUpgradeOpen ? "전투 보상 · 기물 강화" : "쉼터 · 행동 1회"
      ) : (
        "진형 계승"
      )}
    </div>
  );
}

export function BattleHeading({ state, rewardUpgradeOpen = false, onEndTurn, endTurnDisabled = false, compactCombat = false }: {
  state: Snapshot; rewardUpgradeOpen?: boolean; onEndTurn?: () => void; endTurnDisabled?: boolean; compactCombat?: boolean;
}) {
  const timeStopped = state.phase === "combat" && state.time_stop?.frozen_owner === 0;
  return (
    <div className="battle-heading" data-time-stop={timeStopped ? "active" : undefined}>
      <div>
        <p className="eyebrow">
          {state.mode === "campaign" ? floorLabel(state.floor, state.final_battle) : "EXPEDITION"} / {state.character}
        </p>
        <h1>{state.encounter}</h1>
        {state.phase === "combat" && state.boss && <div className="boss-status" role="status" aria-label="부족의 독재자 상태">
          <span>샷건 {state.boss.ammo}/{state.boss.max_ammo}</span>
        </div>}
      </div>
      <div className="battle-heading-indicators">
        {state.phase === "combat" && state.boss && <div className="boss-health" role="status" aria-label="부족의 독재자 체력" aria-atomic="true">
          <span className="boss-health-icon" aria-hidden="true">♥</span>
          <div>
            <small>보스 체력</small>
            <strong key={state.boss.hp} className="boss-hp-value">HP {state.boss.hp}</strong>
          </div>
        </div>}
        {!compactCombat && <TurnPill state={state} rewardUpgradeOpen={rewardUpgradeOpen} />}
        {!compactCombat && state.phase === "combat" && state.capabilities.can_end_turn && onEndTurn && <button className="primary turn-end-button" disabled={endTurnDisabled} onClick={onEndTurn}>턴 종료</button>}
      </div>
    </div>
  );
}
