import type { CompendiumPiece } from "../Compendium";
import type { Ability, BossState, EnemyInspection, Piece, Snapshot } from "../types";
import { isSubspaceCell } from "../board/boardCoords";
import { PieceImage } from "../PieceImage";
import { PieceStatuses } from "../PieceStatuses";
import { ManaIcon } from "./ManaIcon";
import { movementInfo, randomAbilityCategoryLabels } from "./pieceInfo";
import { abilityVariantKey, resolvePieceMoveManaCost } from "./pieceInspectionData";

function enemyEffectNote(effect: NonNullable<EnemyInspection["effects"]>[number]): string | null {
  switch (effect.effect_id) {
    case "ignite_explosives":
      return `점화 가능 · 표시된 점선 범위(${effect.area.length}칸)가 점화 시 영향 받음`;
    case "plant_explosive":
      return `폭발물 설치 가능 · 인접 대상 ${effect.targets.length}기`;
    case "divine_egg_hatch":
      return `부화 폭발 예정 범위 표시됨 (${effect.area.length}칸)`;
    case "position_shift":
      return `위치 쉬프트 가능 · 보드 위 교환 가능 대상 ${effect.targets.length}기`;
    case "unequal_exchange": {
      const hitCount = Math.min(effect.area.length, effect.possible_hits?.length ?? 0);
      return `불평등 교환 가능 · 시체 ${effect.area.length}구 소모 → 무작위 비로얄 ${hitCount}기 피해 1 (후보 ${effect.possible_hits?.length ?? 0}기)`;
    }
    case "vampirism":
      return `흡혈 가능 · 사거리 내 대상 ${effect.targets.length}기 (대상 체력 -2, 자신 체력 +2)`;
    case "whirlwind":
      return `소용돌이 가능 · 재배치 대상 ${effect.area.length}기 (태풍·상대 로얄 고정)`;
    case "escort":
      return `연행 가능 · 대상 ${effect.targets.length}기 → 인접 빈 칸 ${effect.area.length}칸`;
    case "space_expansion":
      return `공간 팽창 가능 · 시전 후 게릴라의 두 번째 턴이 끝날 때까지 외곽 ${effect.area.length}칸 개방`;
    case "time_stop":
      return `시간정지 가능 · 상대의 다음 3턴 동안 행동 제한`;
    case "space_erasure":
      return `공간 삭제 가능 · 대상 ${effect.targets.length}기 → 인접 빈 칸 ${effect.area.length}칸`;
    case "build_barrier":
      return `방벽 설치 가능 · 인접한 빈 칸 ${effect.targets.length}곳`;
    case "annihilation":
      return `소멸 가능 · 인접 ${effect.area.length}칸의 모든 기물 체력 무관 즉시 제거`;
    default:
      return null;
  }
}

export function PieceInspector({
  piece: selectedPiece,
  enemy: inspectedEnemy,
  abilities,
  activeAbility,
  canUseAbility,
  inputEnabled,
  onAbility,
  usesMoveRights,
  usesManaMovement = false,
  compendiumPieces = [],
  boss: encounterBoss,
  initiativeRemaining,
  enemyEffects,
  subspace,
  timeStop,
  corpseCount = 0,
}: {
  piece: Piece;
  enemy: boolean;
  abilities: Ability[];
  activeAbility: Ability | null;
  canUseAbility: boolean;
  inputEnabled: boolean;
  onAbility: (ability: Ability) => void;
  usesMoveRights: boolean;
  usesManaMovement?: boolean;
  compendiumPieces?: CompendiumPiece[];
  boss: BossState | null;
  initiativeRemaining: number;
  enemyEffects?: EnemyInspection["effects"];
  subspace?: Snapshot["subspace"];
  timeStop?: Snapshot["time_stop"];
  corpseCount?: number;
}) {
  const selectedMovement = movementInfo(selectedPiece);
  const boss = selectedPiece.boss ?? (encounterBoss?.actor_id === selectedPiece.id ? encounterBoss : null);
  const inSubspace = isSubspaceCell(selectedPiece.cell);
  const moveManaCost = resolvePieceMoveManaCost(selectedPiece, compendiumPieces, usesManaMovement);
  const abilityInfoByKey = new Map((selectedPiece.active_ability_info ?? []).map((entry) => [abilityVariantKey(entry), entry]));
  const showAbilityButtons = canUseAbility && !inspectedEnemy;
  const abilityButtonKeys = new Set(abilities.map(abilityVariantKey));
  return (
    <section className={`selected-piece-info ${inspectedEnemy ? "enemy-piece-info" : ""}`} aria-label={`${selectedPiece.owner === 2 ? "중립" : inspectedEnemy ? "적" : "아군"} 기물 정보`}>
      <PieceImage
        pieceKey={selectedPiece.image_key ?? selectedPiece.key}
        owner={selectedPiece.owner}
      />
      <div>
        <strong>
          {selectedPiece.name} {selectedPiece.royal && <span className="royal-info">★ 로얄</span>}
        </strong>
        {selectedPiece.stats && <p>체력 {selectedPiece.stats.health}/{selectedPiece.stats.max_health} · 공격력 {selectedPiece.stats.attack}
          {usesMoveRights && ` · 행마권 ${selectedPiece.stats.move_rights}`}<br />분류 {({pawn:"폰",minor:"마이너",major:"메이져",other:"별도"})[selectedPiece.class ?? "other"]} · 기물점수 {selectedPiece.score}{selectedPiece.stats.disarmed ? " · 비무장" : ""}</p>}
        {moveManaCost && (
          <p className={`piece-mana-cost${moveManaCost.forRecruit ? " recruit" : ""}`}>
            <ManaIcon />
            <span>
              행마 마나 {moveManaCost.cost}
              {moveManaCost.forRecruit ? " (영입 후 아군 사용 시)" : ""}
            </span>
          </p>
        )}
        {selectedMovement && <p><b>행마:</b> {selectedMovement.movement}</p>}
        {selectedMovement?.special && <p>{selectedMovement.special}</p>}
        {(selectedPiece.random_abilities ?? []).map((ability) => (
          <small className="effect-note" key={`random:${ability.id}`} data-random-ability={ability.key}>
            <b>{randomAbilityCategoryLabels[ability.category]} · {ability.icon} {ability.name}</b> — {ability.description}
          </small>
        ))}
        {boss && <small className="effect-note">
          HP {boss.hp} · 샷건 {boss.ammo}/{boss.max_ammo}
          {boss.hook_name && ` · 갈고리 대상: ${boss.hook_name} (자신의 다음 턴에 끌어옴)`}
        </small>}
        {boss?.learned.length ? <small className="effect-note">습득 행마: {boss.learned.join(", ")}</small> : null}
        {boss?.learned_abilities.map((ability) => <small className="effect-note" key={ability.name}><b>제왕학 · {ability.name}</b> — {ability.description}</small>)}
        {showAbilityButtons && abilities.map((ability) => {
          const targetless = ability.min_targets === 0 && ability.max_targets === 0;
          const usable = targetless || ability.targets.length >= ability.min_targets;
          const key = abilityVariantKey(ability);
          const info = abilityInfoByKey.get(key);
          const manaCost = ability.mana_cost ?? info?.mana_cost ?? 0;
          const cooldownTurns = ability.cooldown ?? info?.cooldown ?? 0;
          const condition = ability.condition ?? info?.condition;
          return (
            <button
              key={key}
              className={`ability-button ${activeAbility?.id === ability.id && activeAbility.copied_kind === ability.copied_kind ? "selected" : ""}`}
              title={ability.description}
              onClick={() => onAbility(ability)}
              disabled={!inputEnabled || !usable}
            >
              <span className="ability-btn-head">
                <strong>{ability.name}</strong>
                <span className="ability-btn-action">{targetless ? "즉시 발동" : usable ? "대상 선택 →" : "대상 없음"}</span>
              </span>
              <span className="ability-btn-meta" aria-label="능력 소비 및 쿨타임">
                <span className="ability-meta-chip mana">
                  <ManaIcon className="ability-btn-mana-icon" />
                  능력 마나 {manaCost}
                </span>
                <span className="ability-meta-chip cooldown">
                  쿨타임 {cooldownTurns > 0 ? `${cooldownTurns}턴` : "없음"}
                </span>
                {condition && <span className="ability-meta-chip">{condition}</span>}
              </span>
            </button>
          );
        })}
        {showAbilityButtons && (selectedPiece.ability_cooldowns ?? [])
          .filter((cd) => cd.remaining > 0 && !abilityButtonKeys.has(abilityVariantKey(cd)))
          .map((cd) => {
            const key = abilityVariantKey(cd);
            const info = abilityInfoByKey.get(key);
            const manaCost = info?.mana_cost ?? 0;
            const baseCooldown = cd.cooldown > 0 ? `${cd.cooldown}턴` : "없음";
            return (
              <button
                key={`cooldown:${key}`}
                type="button"
                className="ability-button on-cooldown"
                disabled
                title={`${cd.name} · 능력 마나 ${manaCost} · 기본 쿨타임 ${baseCooldown} · 남은 쿨타임 ${cd.remaining}턴`}
              >
                <span className="ability-btn-head">
                  <strong>{cd.name}</strong>
                  <span className="ability-btn-action">{cd.remaining}턴 남음</span>
                </span>
                <span className="ability-btn-meta">
                  <span className="ability-meta-chip mana">
                    <ManaIcon className="ability-btn-mana-icon" />
                    능력 마나 {manaCost}
                  </span>
                  <span className="ability-meta-chip cooldown">쿨타임 {baseCooldown}</span>
                  <span className="ability-meta-chip cooldown-remaining">남은 {cd.remaining}턴</span>
                </span>
              </button>
            );
          })}
        {(selectedPiece.ability_cooldowns ?? [])
          .filter((cd) => !showAbilityButtons || (cd.remaining === 0 && !abilityButtonKeys.has(abilityVariantKey(cd))))
          .map((cd) => {
            const key = abilityVariantKey(cd);
            const manaCost = abilityInfoByKey.get(key)?.mana_cost ?? 0;
            const baseCooldown = cd.cooldown > 0 ? `${cd.cooldown}턴` : "없음";
            return (
              <small className="effect-note" key={`cd-note:${key}`} data-cooldown-id={cd.id}>
                {cd.name} · 능력 마나 {manaCost} · 기본 쿨타임 {baseCooldown}
                {cd.remaining > 0 ? ` · 남은 쿨타임 ${cd.remaining}턴` : ""}
              </small>
            );
          })}
        <PieceStatuses statuses={selectedPiece.statuses} compact details />
        {typeof selectedPiece.hatch_turns_remaining === "number" && (
          <small className="effect-note hatch-note">
            부화까지 {selectedPiece.owner === 0 ? "내" : "적"} 턴 종료 {selectedPiece.hatch_turns_remaining}회
            {selectedPiece.owner === 1 && selectedPiece.royal && " · 부화 전에 알을 파괴하면 승리"}
          </small>
        )}
        {subspace && (subspace.actor_id === selectedPiece.id || inSubspace) && (
          <small className="effect-note timed-note">
            아공간 활성 · 남은 {subspace.remaining}수{inSubspace ? " · 현재 아공간 체류 중 (상대 공격·효과 불가)" : ""}
          </small>
        )}
        {timeStop && timeStop.actor_id === selectedPiece.id && (
          <small className="effect-note timed-note">
            시간정지 활성 · 남은 {timeStop.remaining}수 · 상대는 턴 종료만 가능
          </small>
        )}
        {inspectedEnemy && selectedPiece.key === "pregnant_ghost" && corpseCount > 0 && !enemyEffects?.some((effect) => effect.effect_id === "unequal_exchange") && (
          <small className="effect-note">현재 보드 위 시체 {corpseCount}구</small>
        )}
        {inspectedEnemy && enemyEffects?.map((effect) => {
          const note = enemyEffectNote(effect);
          return note ? <small className="effect-note" key={effect.effect_id} data-effect-note={effect.effect_id}>{note}</small> : null;
        })}
        {initiativeRemaining > 0 && <small className="effect-note">선공권 보호 · 상대의 포획 제한 · 남은 상대 턴 {initiativeRemaining}회</small>}
        {selectedPiece.ward && <small className="effect-note">가호 · 다음 포획 시 공격 무효</small>}
        {selectedPiece.self_defense && <small className="effect-note">호신용품 · 직접 포획되면 포획한 적도 사망</small>}
        {selectedPiece.absorbed_moves.length > 0 && <small className="effect-note">흡수한 행마 · {selectedPiece.absorbed_moves.join(", ")}</small>}
      </div>
    </section>
  );
}
