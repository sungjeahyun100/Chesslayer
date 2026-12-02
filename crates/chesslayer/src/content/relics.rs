//! Stable relic IDs and Chesslayer opening presets, not canonical chess positions.
use crate::{PieceId, Position};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relic {
    DesireBag,
    GhostBoots,
    FullyArmed,
    Pride,
    AlekhineMuzzle,
    PalaceFamily,
    DevilSugar,
    Sugar,
    Omnipotence,

    Haste,
    SelfDefense,
    KingsIndian,
    QueensIndian,
    Hedgehog,
    Initiative,
    IceCream,
    Reinforcement,
    CarnivalFlare,
    SilverCutlery,
    EmptyGoblet,
    TornMenu,
    LastPlate,
    GoldenTray,
    SmilingMask,
    EternalFeastBell,
    FireControl,
    BallisticComputer,
    ReconScope,
    Silencer,
    RecruitmentOffice,
    WarBonds,
    PopulationMobilization,
    AmmunitionLine,
    GunMount,
    StrawberryIceCream,
    BlueberryIceCream,
    PpongttaIceCream,
}

/// Rules queried at expedition and battle boundaries. These are composed once per
/// setup, or read from the same definitions for the map preview.
#[derive(Default)]
pub(crate) struct RelicOpening {
    pub options: crate::BattleOptions,
    pub initial_mana: Option<u32>,
    pub draw: usize,
    pub random_move_rights: u32,
    pub attack: i32,
    pub score: i32,
    pub remove_random_nonroyal: bool,
    pub recruit_rear_pawn: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunRule {
    CarryHealth,
    CarryAttack,
    CarrySelectedMoveRights,
    CarryMana,
    Reinforce,
    ProtectHunger,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpeningTargets {
    AllLiving,
    LivingAllies,
    FirstEnemyNonroyal,
}

#[derive(Clone, Copy)]
pub(crate) enum AccuracyCondition {
    Allied,
    HasFired,
    Stationary,
}

#[derive(Clone, Copy)]
pub(crate) enum RelicTrigger {
    CorpseMeal { number: Option<u32> },
    RegularLoss { every: u8 },
    AlliedShotHit { minimum: u8 },
    UnblockedAlliedShotHit,
}

#[derive(Clone, Copy)]
pub(crate) enum RelicReward {
    Apply(&'static [crate::AbilityEffect]),
    ChooseAllyAgility {
        range: i32,
        amount: u8,
        prompt: &'static str,
    },
    ChooseEnemyHunger {
        range: i32,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct RelicAbility {
    pub id: crate::AbilityId,
    pub trigger: RelicTrigger,
    pub limit: crate::AbilityLimit,
    pub reward: RelicReward,
}

#[derive(Clone, Copy)]
pub(crate) enum RelicEffect {
    Actions(u8),
    EnemyRacingGoal(i32),
    SelfDefense,
    Initiative,
    InitialMana(u32),
    OpeningDraw(usize),
    RandomMoveRights(u32),
    AlliedAttack(i32),
    AlliedScore(i32),
    RemoveRandomNonroyal,
    RecruitRearPawn,
    OpeningStatus(OpeningTargets, crate::content::statuses::StatusId, u8),
    Formation(&'static [(i32, i32); 16]),
    RunRule(RunRule),
    ShotAccuracy(AccuracyCondition, i32),
    Reaction(RelicAbility),
}

impl Relic {
    pub(crate) fn effects(self) -> &'static [RelicEffect] {
        use self::RunRule as Rule;
        use crate::content::statuses::StatusId;
        use crate::AbilityEffect::{CurrentPlayerResource, GrantStatus, PlayerResources};
        use crate::AbilityLimit::{OncePerBattle, OncePerTurn, Unlimited};
        use RelicEffect::*;
        use RelicReward::*;
        use RelicTrigger::*;
        match self {
            Self::DesireBag => &[OpeningDraw(2)],
            Self::GhostBoots => &[RandomMoveRights(2)],
            Self::FullyArmed => &[AlliedAttack(1)],
            Self::Pride => &[AlliedScore(2)],
            Self::AlekhineMuzzle => &[Formation(&ALEKHINE_MUZZLE)],
            Self::PalaceFamily => &[Formation(&PALACE_FAMILY)],
            Self::DevilSugar => &[InitialMana(4), RemoveRandomNonroyal],
            Self::Sugar => &[InitialMana(4)],
            Self::Omnipotence => &[EnemyRacingGoal(7)],
            Self::Haste => &[Actions(super::HASTE_ACTIONS)],
            Self::SelfDefense => &[SelfDefense],
            Self::KingsIndian => &[Formation(&KIA)],
            Self::QueensIndian => &[Formation(&QID)],
            Self::Hedgehog => &[Formation(&HEDGEHOG)],
            Self::Initiative => &[Initiative],
            Self::IceCream => &[RunRule(Rule::CarryMana)],
            Self::Reinforcement => &[RunRule(Rule::Reinforce)],
            Self::CarnivalFlare => &[
                OpeningStatus(OpeningTargets::AllLiving, StatusId::Ingredient, 1),
                OpeningStatus(OpeningTargets::LivingAllies, StatusId::Blessing, 1),
            ],
            Self::TornMenu => &[OpeningStatus(
                OpeningTargets::FirstEnemyNonroyal,
                StatusId::Hunger,
                1,
            )],
            Self::LastPlate => &[RunRule(Rule::ProtectHunger)],
            Self::SilverCutlery => &[Reaction(RelicAbility {
                id: crate::AbilityId("first_meal_draw"),
                trigger: CorpseMeal { number: Some(1) },
                limit: Unlimited,
                reward: Apply(&[PlayerResources { draw: 1, mana: 0 }]),
            })],
            Self::EmptyGoblet => &[Reaction(RelicAbility {
                id: crate::AbilityId("meal_mana"),
                trigger: CorpseMeal { number: None },
                limit: OncePerTurn,
                reward: Apply(&[PlayerResources { draw: 0, mana: 1 }]),
            })],
            Self::GoldenTray => &[Reaction(RelicAbility {
                id: crate::AbilityId("meal_agility"),
                trigger: CorpseMeal { number: None },
                limit: OncePerTurn,
                reward: ChooseAllyAgility {
                    range: 1,
                    amount: 1,
                    prompt: "금박 쟁반: 민첩을 받을 아군 선택",
                },
            })],
            Self::SmilingMask => &[Reaction(RelicAbility {
                id: crate::AbilityId("meal_hunger"),
                trigger: CorpseMeal { number: None },
                limit: OncePerBattle,
                reward: ChooseEnemyHunger { range: 8 },
            })],
            Self::EternalFeastBell => &[Reaction(RelicAbility {
                id: crate::AbilityId("third_meal_supplies"),
                trigger: CorpseMeal { number: Some(3) },
                limit: Unlimited,
                reward: Apply(&[PlayerResources { draw: 2, mana: 1 }]),
            })],
            Self::FireControl => &[ShotAccuracy(AccuracyCondition::Allied, 10)],
            Self::ReconScope => &[ShotAccuracy(AccuracyCondition::Allied, 15)],
            Self::BallisticComputer => &[ShotAccuracy(AccuracyCondition::HasFired, 10)],
            Self::GunMount => &[ShotAccuracy(AccuracyCondition::Stationary, 15)],
            Self::RecruitmentOffice => &[RecruitRearPawn],
            Self::WarBonds => &[Reaction(RelicAbility {
                id: crate::AbilityId("regular_loss_draw"),
                trigger: RegularLoss { every: 3 },
                limit: Unlimited,
                reward: Apply(&[PlayerResources { draw: 1, mana: 0 }]),
            })],
            Self::AmmunitionLine => &[Reaction(RelicAbility {
                id: crate::AbilityId("hit_supplies"),
                trigger: AlliedShotHit { minimum: 2 },
                limit: OncePerTurn,
                reward: Apply(&[CurrentPlayerResource(1)]),
            })],
            Self::Silencer => &[Reaction(RelicAbility {
                id: crate::AbilityId("first_hit_agility"),
                trigger: UnblockedAlliedShotHit,
                limit: OncePerBattle,
                reward: Apply(&[GrantStatus(StatusId::Agility, 1)]),
            })],
            // This retired relic never had a combat revival trigger. Keep old
            // sandbox/replay behavior and its original pending UI status.
            Self::PopulationMobilization => &[],
            Self::StrawberryIceCream => &[RunRule(Rule::CarryHealth)],
            Self::BlueberryIceCream => &[RunRule(Rule::CarryAttack)],
            Self::PpongttaIceCream => &[RunRule(Rule::CarrySelectedMoveRights)],
        }
    }

    pub(crate) fn enables(self, rule: RunRule) -> bool {
        self.effects()
            .iter()
            .any(|e| matches!(e, RelicEffect::RunRule(r) if *r == rule))
    }
}

pub(crate) fn enables(relics: &[Relic], rule: RunRule) -> bool {
    relics.iter().any(|r| r.enables(rule))
}

impl RelicOpening {
    pub fn from_relics(relics: &[Relic]) -> Self {
        use RelicEffect::*;
        let mut opening = Self::default();
        for effect in relics
            .iter()
            .enumerate()
            .filter(|(index, relic)| !relics[..*index].contains(relic))
            .flat_map(|(_, r)| r.effects())
            .copied()
        {
            match effect {
                Actions(n) => opening.options.actions_per_turn = n,
                EnemyRacingGoal(rank) => opening.options.enemy_racing_goal = Some(rank),
                SelfDefense => opening.options.self_defense = true,
                Initiative => opening.options.initiative = true,
                InitialMana(n) => opening.initial_mana = Some(n),
                OpeningDraw(n) => opening.draw += n,
                RandomMoveRights(n) => opening.random_move_rights += n,
                AlliedAttack(n) => opening.attack += n,
                AlliedScore(n) => opening.score += n,
                RemoveRandomNonroyal => opening.remove_random_nonroyal = true,
                RecruitRearPawn => opening.recruit_rear_pawn = true,
                OpeningStatus(..) | Formation(_) | RunRule(_) | ShotAccuracy(..) | Reaction(_) => {}
            }
        }
        opening
    }
}

pub const RELIC_REWARD_POOL: &[Relic] = &[
    Relic::SelfDefense,
    Relic::KingsIndian,
    Relic::QueensIndian,
    Relic::Hedgehog,
    Relic::Initiative,
    Relic::IceCream,
];
pub const INITIATIVE_TURNS: u8 = 10;

// Entries correspond to permanent standard-roster IDs 1..=16, never current kinds.
// Coordinates: a8=(0,0), h1=(7,7). See docs/RELICS.md for the full square table.
pub const KIA: [(i32, i32); 16] = [
    (0, 7),
    (3, 6),
    (2, 7),
    (3, 7),
    (6, 7),
    (6, 6),
    (5, 5),
    (5, 7),
    (0, 6),
    (1, 6),
    (2, 6),
    (3, 5),
    (4, 6),
    (5, 6),
    (6, 5),
    (7, 6),
];
pub const QID: [(i32, i32); 16] = [
    (0, 7),
    (3, 6),
    (1, 6),
    (3, 7),
    (6, 7),
    (4, 6),
    (5, 5),
    (5, 7),
    (0, 6),
    (1, 5),
    (2, 6),
    (3, 4),
    (4, 5),
    (5, 6),
    (6, 6),
    (7, 6),
];
pub const HEDGEHOG: [(i32, i32); 16] = [
    (2, 7),
    (3, 6),
    (1, 6),
    (2, 6),
    (6, 7),
    (4, 6),
    (5, 5),
    (4, 7),
    (0, 5),
    (1, 5),
    (2, 5),
    (3, 5),
    (4, 5),
    (5, 6),
    (6, 6),
    (7, 6),
];

impl Relic {
    pub fn rarity(self) -> crate::content::cards::avenger::Rarity {
        use crate::content::cards::avenger::Rarity::*;
        match self {
            Self::DesireBag => Common,
            Self::GhostBoots => Rare,
            Self::FullyArmed => Rare,
            Self::Pride => Rare,
            Self::AlekhineMuzzle => Epic,
            Self::PalaceFamily => Epic,
            Self::DevilSugar => Epic,
            Self::Sugar => Legendary,
            Self::Omnipotence => Legendary,
            Self::IceCream
            | Self::Initiative
            | Self::StrawberryIceCream
            | Self::BlueberryIceCream
            | Self::PpongttaIceCream => Legendary,
            _ => Common,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Haste => "민첩성",
            Self::DesireBag => "욕망의 가방",
            Self::GhostBoots => "유체화 신발",
            Self::FullyArmed => "완전무장",
            Self::Pride => "오만함",
            Self::AlekhineMuzzle => "알레킨의 총구",
            Self::PalaceFamily => "궁궐농밀 아기만들기",
            Self::DevilSugar => "악마의 설탕",
            Self::Sugar => "설탕",
            Self::Omnipotence => "전능",

            Self::SelfDefense => "호신용품",
            Self::KingsIndian => "인디언 킹의 전략책",
            Self::QueensIndian => "인디언 퀸의 전략책",
            Self::Hedgehog => "고슴도치의 지혜",
            Self::Initiative => "선공권",
            Self::IceCream => "아이스크림",
            Self::Reinforcement => "충원",
            Self::CarnivalFlare => "카니발의 신호탄",
            Self::SilverCutlery => "은제 식기",
            Self::EmptyGoblet => "빈 술잔",
            Self::TornMenu => "찢어진 메뉴판",
            Self::LastPlate => "마지막 접시",
            Self::GoldenTray => "금박 쟁반",
            Self::SmilingMask => "웃는 가면",
            Self::EternalFeastBell => "영원한 향연의 종",
            Self::FireControl => "사격 통제장치",
            Self::BallisticComputer => "탄도 계산기",
            Self::ReconScope => "정찰 망원경",
            Self::Silencer => "소음기",
            Self::RecruitmentOffice => "징병 사무소",
            Self::WarBonds => "전쟁 채권",
            Self::PopulationMobilization => "인구 동원령",
            Self::AmmunitionLine => "탄약 생산 라인",
            Self::GunMount => "포대 고정 장치",
            Self::StrawberryIceCream => "딸기 아이스크림",
            Self::BlueberryIceCream => "블루베리 아이스크림",
            Self::PpongttaIceCream => "뽕따맛 아이스크림",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Haste => "아군 부대가 한 턴에 최대 두 번 움직일 수 있습니다.",
            Self::DesireBag => "전투 시작 시 카드 2장 추가 드로우.",
            Self::GhostBoots => "전투 시작 시 무작위 아군 하나에 행마권 2.",
            Self::FullyArmed => "모든 아군의 공격력 +1.",
            Self::Pride => "모든 아군의 기물점수 +2.",
            Self::AlekhineMuzzle => "d3 룩, d2 룩, d1 퀸을 포함한 알레킨의 총 프리셋으로 시작. 가장 최근 진형 적용.",
            Self::PalaceFamily => "f1 룩, g1 킹, h1 퀸과 f2·g2·h2 폰을 포함한 프리셋으로 시작. 가장 최근 진형 적용.",
            Self::DevilSugar => "초기 마나 4. 전투 시작 시 무작위 아군 비로얄 하나 제거. 마나 설정은 중첩되지 않음.",
            Self::Sugar => "초기 마나 4. 마나 설정은 중첩되지 않음.",
            Self::Omnipotence => "적 로얄이 아군 마지막 랭크에 도착하면 패배. 아군 로얄 제거만으로는 패배하지 않습니다.",

            Self::SelfDefense => "전투 시작 시 무작위 아군 하나를 보호합니다. 적에게 직접 포획되어 사망하면 포획한 적도 사망합니다.",
            Self::KingsIndian => "다음 전투부터 아군을 킹사이드 피앙케토의 KIA 프리셋으로 배치합니다. 가장 최근에 얻은 시작 진형만 적용됩니다.",
            Self::QueensIndian => "다음 전투부터 아군을 백 진영으로 변환한 b파일 피앙케토의 QID 프리셋으로 배치합니다. 가장 최근에 얻은 시작 진형만 적용됩니다.",
            Self::Hedgehog => "다음 전투부터 아군을 백 진영의 헤지호그 프리셋으로 배치합니다. 가장 최근에 얻은 시작 진형만 적용됩니다.",
            Self::Initiative => "전투마다 적 턴 10회 동안 적의 일반 포획을 막습니다. 아군의 일반 포획이 성공하면 즉시 해제됩니다. 가호로 취소된 포획과 카드 제거는 해제하지 않습니다.",
            Self::IceCream => "플레이어 턴 시작마다 남은 코스트에 3을 더합니다. 전투 종료 시 누적 코스트가 초기화됩니다.",
            Self::Reinforcement => "전투 종료 후 죽은 기물 중 하나를 선택해 시작 기물과 초기 상태로 부활시킵니다.",
            Self::CarnivalFlare => "매 전투 시작 시 양 진영의 살아 있는 기물에 식재료를, 아군에게 황충의 축복을 부여합니다.",
            Self::SilverCutlery => "매 전투 아군의 첫 시체 포획 시 카드 한 장을 뽑습니다.",
            Self::EmptyGoblet => "턴마다 아군의 첫 시체 포획 시 마나 1을 회복합니다.",
            Self::TornMenu => "전투 시작 시 무작위 적 비로얄 하나에 공복을 부여합니다.",
            Self::LastPlate => "전투 종료 시 허기가 악화될 아군 하나를 선택해 이번 악화를 막습니다.",
            Self::GoldenTray => "턴당 한 번, 아군이 시체를 포획하면 인접한 다른 아군 하나에 민첩 1을 부여합니다.",
            Self::SmilingMask => "전투당 한 번, 아군의 시체 포획 시 적 비로얄 하나의 허기를 한 단계 악화합니다.",
            Self::EternalFeastBell => "전투당 한 번, 아군의 세 번째 시체 포획 시 카드 두 장을 뽑고 마나 1을 회복합니다.",
            Self::FireControl => "아군의 사격 명중률이 10%p 증가합니다. 탄약은 창고에 저장되며 턴마다 회복되지 않습니다.",
            Self::BallisticComputer => "기물별로 한 전투에서 두 번째 사격부터 명중률이 10%p 증가합니다.",
            Self::ReconScope => "아군 사격 명중률이 15%p 증가합니다.",
            Self::Silencer => "전투당 첫 사격 명중 시 사수에게 민첩 1을 부여합니다.",
            Self::RecruitmentOffice => "매 전투 시작 시 후방 빈칸에 임시 예비 폰 하나를 배치합니다.",
            Self::WarBonds => "한 전투에서 정규 아군 기물 3기가 적에게 포획당할 때마다 카드 1장을 뽑습니다.",
            Self::PopulationMobilization => "매 전투 첫 아군 부활 시 아군 진영의 빈칸에 임시 예비 폰 하나를 배치합니다.",
            Self::AmmunitionLine => "한 턴에 아군 사격이 2회 명중하면 마나 1을 회복합니다. 턴당 한 번입니다.",
            Self::GunMount => "이번 턴 이동하지 않은 아군 기물의 사격 명중률이 15%p 증가합니다.",
            Self::StrawberryIceCream => "살아남은 아군 기물의 체력을 다음 전투에 이월합니다.",
            Self::BlueberryIceCream => "살아남은 아군 기물의 공격력을 다음 전투에 이월합니다.",
            Self::PpongttaIceCream => "획득 시 아군 기물 하나를 지정합니다. 지정 기물의 남은 행마권은 턴이 지나도 유지됩니다.",
        }
    }
    pub fn formation(self) -> Option<&'static [(i32, i32); 16]> {
        self.effects().iter().find_map(|effect| match effect {
            RelicEffect::Formation(squares) => Some(*squares),
            _ => None,
        })
    }
    pub fn position(self, id: PieceId) -> Option<Position> {
        let &(file, rank) = self.formation()?.get(id.checked_sub(1)? as usize)?;
        Some(Position::new(file, rank))
    }
}

/// Rewards are private to the selected troop in v0.3.0.
pub fn reward_pool(character: &str) -> &'static [Relic] {
    crate::content::characters::definition(character)
        .map_or(RELIC_REWARD_POOL, |squad| squad.relic_pool)
}

pub const PALACE_FAMILY: [(i32, i32); 16] = [
    (3, 7),
    (2, 5),
    (1, 6),
    (7, 7),
    (6, 7),
    (4, 6),
    (5, 5),
    (5, 7),
    (0, 6),
    (1, 5),
    (2, 6),
    (3, 6),
    (4, 5),
    (5, 6),
    (6, 6),
    (7, 6),
];
pub const ALEKHINE_MUZZLE: [(i32, i32); 16] = [
    (3, 6),
    (1, 7),
    (2, 7),
    (3, 7),
    (7, 7),
    (5, 7),
    (4, 7),
    (3, 5),
    (0, 6),
    (1, 6),
    (2, 5),
    (3, 4),
    (4, 5),
    (5, 6),
    (6, 6),
    (7, 6),
];
pub const AVENGER_RELICS: &[Relic] = &[
    Relic::Omnipotence,
    Relic::SelfDefense,
    Relic::KingsIndian,
    Relic::QueensIndian,
    Relic::Hedgehog,
    Relic::IceCream,
    Relic::Initiative,
    Relic::DesireBag,
    Relic::GhostBoots,
    Relic::FullyArmed,
    Relic::Pride,
    Relic::AlekhineMuzzle,
    Relic::PalaceFamily,
    Relic::DevilSugar,
    Relic::Sugar,
    Relic::StrawberryIceCream,
    Relic::BlueberryIceCream,
    Relic::PpongttaIceCream,
];
pub(crate) const LEGACY_AVENGER_RELICS: &[Relic] =
    AVENGER_RELICS.split_at(AVENGER_RELICS.len() - 3).0;
