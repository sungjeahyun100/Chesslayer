import type { Ability, BossState, EnemyInspection, Piece } from "../types";
import { PieceImage } from "../PieceImage";
import { PieceStatuses } from "../PieceStatuses";
import { movementInfo } from "./pieceInfo";

function enemyEffectNote(effect: NonNullable<EnemyInspection["effects"]>[number]): string | null {
  if (effect.effect_id === "ignite_explosives") {
    return `점화 가능 · 표시된 점선 범위(${effect.area.length}칸)가 점화 시 영향 받음`;
  }
  if (effect.effect_id === "plant_explosive") {
    return `폭발물 설치 가능 · 인접 대상 ${effect.targets.length}기`;
  }
  if (effect.effect_id === "divine_egg_hatch") {
    return `부화 폭발 예정 범위 표시됨 (${effect.area.length}칸)`;
  }
  return null;
}

export function PieceInspector({ piece: selectedPiece, enemy: inspectedEnemy, abilities, activeAbility, canUseAbility, inputEnabled, onAbility, boss, initiativeRemaining, enemyEffects }: {
  piece: Piece; enemy: boolean; abilities: Ability[]; activeAbility: Ability | null; canUseAbility: boolean;
  inputEnabled: boolean; onAbility: (ability: Ability) => void; boss: BossState | null; initiativeRemaining: number;
  enemyEffects?: EnemyInspection["effects"];
}) {
  const selectedMovement = movementInfo(selectedPiece);
  return (
    <section className={`selected-piece-info ${inspectedEnemy ? "enemy-piece-info" : ""}`} aria-label={`${inspectedEnemy ? "적" : "아군"} 기물 정보`}>
      <PieceImage
        pieceKey={selectedPiece.key}
        owner={selectedPiece.owner}
      />
      <div>
        <strong>
          {selectedPiece.name} {selectedPiece.royal && <span className="royal-info">★ 로얄</span>}
        </strong>
        {selectedPiece.stats && <p>체력 {selectedPiece.stats.health}/{selectedPiece.stats.max_health} · 공격력 {selectedPiece.stats.attack} · 행마권 {selectedPiece.stats.move_rights}<br />분류 {({pawn:"폰",minor:"마이너",major:"메이져",other:"별도"})[selectedPiece.class ?? "other"]} · 기물점수 {selectedPiece.score}{selectedPiece.stats.disarmed ? " · 비무장" : ""}</p>}
        {selectedMovement && <p><b>행마:</b> {selectedMovement.movement}</p>}
        {selectedMovement?.special && <p>{selectedMovement.special}</p>}
        {selectedPiece.key === "tribal_dictator" && boss && <small className="effect-note">
          HP {boss.hp} · 샷건 {boss.ammo}/{boss.max_ammo}
          {boss.hook_name && ` · 갈고리 대상: ${boss.hook_name} (다음 적 턴에 끌어옴)`}
        </small>}
        {selectedPiece.key === "tribal_dictator" && boss?.learned.length ? <small className="effect-note">습득 행마: {boss.learned.join(", ")}</small> : null}
        {selectedPiece.key === "tribal_dictator" && boss?.learned_abilities.map((ability) => <small className="effect-note" key={ability.name}><b>제왕학 · {ability.name}</b> — {ability.description}</small>)}
        {canUseAbility && !inspectedEnemy && abilities.map((ability) => <button key={ability.id} className={`ability-button ${activeAbility?.id === ability.id ? "selected" : ""}`}
          title={ability.description} onClick={() => onAbility(ability)}
          disabled={!inputEnabled || ability.targets.length === 0}>{ability.name} <span>{ability.targets.length ? "대상 선택 →" : "대상 없음"}</span></button>)}
        <PieceStatuses statuses={selectedPiece.statuses} compact details />
        {typeof selectedPiece.hatch_turns_remaining === "number" && (
          <small className="effect-note hatch-note">
            부화까지 적 턴 종료 {selectedPiece.hatch_turns_remaining}회 · 부화 전에 알을 파괴하면 승리
          </small>
        )}
        {inspectedEnemy && enemyEffects?.map((effect) => {
          const note = enemyEffectNote(effect);
          return note ? <small className="effect-note" key={effect.effect_id}>{note}</small> : null;
        })}
        {initiativeRemaining > 0 && <small className="effect-note">선공권 보호 · 상대의 포획 제한 · 남은 상대 턴 {initiativeRemaining}회</small>}
        {selectedPiece.temporary_upgrade && <small className="effect-note">일시 강화 · 현재 전투에서만 유지</small>}
        {selectedPiece.ward && <small className="effect-note">가호 · 다음 포획 시 공격 무효</small>}
        {selectedPiece.self_defense && <small className="effect-note">호신용품 · 직접 포획되면 포획한 적도 사망</small>}
        {selectedPiece.absorbed_moves.length > 0 && <small className="effect-note">흡수한 행마 · {selectedPiece.absorbed_moves.join(", ")}</small>}
        {selectedPiece.limiter && <small className="effect-note danger">리미터 해제 · 남은 이동 {selectedPiece.limiter.moves_left}회 · 0회가 되면 사망하고 턴 종료</small>}
      </div>
    </section>
  );
}
