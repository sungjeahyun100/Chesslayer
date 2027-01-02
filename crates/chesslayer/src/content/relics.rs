//! Stable relic IDs and Chesslayer opening presets, not canonical chess positions.
use crate::{PieceId, Position};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelicVisualState {
    Active,
    Inactive,
    Passive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relic {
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
    AmmunitionLine,
    GunMount,
    StrawberryIceCream,
    BlueberryIceCream,
    AlekhineBattery,
    FrontlineLeap,
    IrregularAmbush,
    DesperationBanner,
    CellDivision,
    VanguardFrenzy,
    PhantomReinforcements,
    DressCode,
}

/// Rules queried at expedition and battle boundaries. These are composed once per
/// setup, or read from the same definitions for the map preview.
#[derive(Default)]
pub(crate) struct RelicOpening {
    pub options: crate::BattleOptions,
    pub mana_bonus: i32,
    pub random_move_rights: u32,
    pub attack: i32,
    pub royal_bonus: i32,
    pub remove_random_nonroyal: bool,
    pub recruit_rear_pawn: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunRule {
    CarryHealth,
    CarryAttack,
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
    AlliedShotHit { minimum: u8 },
    UnblockedAlliedShotHit,
}

#[derive(Clone, Copy)]
pub(crate) enum RelicReward {
    Apply(&'static [crate::AbilityEffect]),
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
    Active(&'static crate::ActiveAbilityDefinition),
    Actions(u8),
    EnemyRacingGoal(i32),
    SelfDefense,
    Initiative,
    ManaBonus(i32),
    RandomMoveRights(u32),
    AlliedAttack(i32),
    RoyalBonus(i32),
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
        use crate::AbilityEffect::{CurrentPlayerResource, PlayerResources};
        use crate::AbilityLimit::{OncePerBattle, OncePerTurn, Unlimited};
        use RelicEffect::*;
        use RelicReward::*;
        use RelicTrigger::*;
        match self {
            Self::AlekhineBattery => &[Active(&crate::ActiveAbilityDefinition::ALEKHINE_BATTERY)],
            Self::FrontlineLeap => &[Active(&crate::ActiveAbilityDefinition::FRONTLINE_LEAP)],
            // These use dedicated battle handlers with per-piece state.
            Self::IrregularAmbush | Self::DesperationBanner | Self::CellDivision
            | Self::VanguardFrenzy | Self::PhantomReinforcements | Self::DressCode => &[],
            Self::GhostBoots => &[RandomMoveRights(2)],
            Self::FullyArmed => &[AlliedAttack(1)],
            Self::Pride => &[RoyalBonus(1)],
            Self::AlekhineMuzzle => &[Formation(&ALEKHINE_MUZZLE)],
            Self::PalaceFamily => &[Formation(&PALACE_FAMILY)],
            Self::DevilSugar => &[ManaBonus(2), RemoveRandomNonroyal],
            Self::Sugar => &[ManaBonus(1)],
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
            Self::EmptyGoblet => &[Reaction(RelicAbility {
                id: crate::AbilityId("meal_mana"),
                trigger: CorpseMeal { number: None },
                limit: OncePerTurn,
                reward: Apply(&[PlayerResources { mana: 1 }]),
            })],
            Self::GoldenTray => &[Reaction(RelicAbility {
                id: crate::AbilityId("tray_meal_mana"),
                trigger: CorpseMeal { number: None },
                limit: OncePerTurn,
                reward: Apply(&[PlayerResources { mana: 1 }]),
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
                reward: Apply(&[PlayerResources { mana: 1 }]),
            })],
            Self::FireControl => &[ShotAccuracy(AccuracyCondition::Allied, 10)],
            Self::ReconScope => &[ShotAccuracy(AccuracyCondition::Allied, 15)],
            Self::BallisticComputer => &[ShotAccuracy(AccuracyCondition::HasFired, 10)],
            Self::GunMount => &[ShotAccuracy(AccuracyCondition::Stationary, 15)],
            Self::RecruitmentOffice => &[RecruitRearPawn],
            Self::AmmunitionLine => &[Reaction(RelicAbility {
                id: crate::AbilityId("hit_supplies"),
                trigger: AlliedShotHit { minimum: 2 },
                limit: OncePerTurn,
                reward: Apply(&[CurrentPlayerResource(1)]),
            })],
            Self::Silencer => &[Reaction(RelicAbility {
                id: crate::AbilityId("first_hit_mana"),
                trigger: UnblockedAlliedShotHit,
                limit: OncePerBattle,
                reward: Apply(&[PlayerResources { mana: 1 }]),
            })],
            Self::StrawberryIceCream => &[RunRule(Rule::CarryHealth)],
            Self::BlueberryIceCream => &[RunRule(Rule::CarryAttack)],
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
                ManaBonus(n) => opening.mana_bonus = opening.mana_bonus.max(n),
                RandomMoveRights(n) => opening.random_move_rights += n,
                AlliedAttack(n) => opening.attack += n,
                RoyalBonus(n) => opening.royal_bonus += n,
                RemoveRandomNonroyal => opening.remove_random_nonroyal = true,
                RecruitRearPawn => opening.recruit_rear_pawn = true,
                Active(_) | OpeningStatus(..) | Formation(_) | RunRule(_) | ShotAccuracy(..) | Reaction(_) => {}
            }
        }
        opening
    }
}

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
    pub fn rarity(self) -> Rarity {
        use Rarity::*;
        match self {
            Self::AlekhineBattery | Self::FrontlineLeap | Self::DesperationBanner
            | Self::PhantomReinforcements => Rare,
            Self::CellDivision => Legendary,
            Self::DressCode => Epic,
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
            | Self::BlueberryIceCream => Legendary,
            _ => Common,
        }
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::AlekhineBattery => "알레킨의 포대",
            Self::FrontlineLeap => "전선 도약",
            Self::IrregularAmbush => "변칙 기습",
            Self::DesperationBanner => "결사대의 깃발",
            Self::CellDivision => "세포 분열",
            Self::VanguardFrenzy => "선봉의 광기",
            Self::PhantomReinforcements => "환각의 증원",
            Self::DressCode => "복장 불량",
            Self::Haste => "민첩성",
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
            Self::AmmunitionLine => "탄약 생산 라인",
            Self::GunMount => "포대 고정 장치",
            Self::StrawberryIceCream => "딸기 아이스크림",
            Self::BlueberryIceCream => "블루베리 아이스크림",
        }
    }
    pub const fn description(self) -> &'static str {
        match self {
            Self::AlekhineBattery => "턴당 한 번, 같은 가로줄이나 세로줄에서 사이가 빈 아군 룩 계열과 퀸 계열의 위치를 교환합니다. 마나와 턴을 소모하지 않으며, 로얄이 포함되면 마나 +1. 교환 후 아군 로얄이 공격받는 수는 금지됩니다.",
            Self::FrontlineLeap => "전투당 두 번, 상하 또는 좌우로 아군 폰 계열 두 기 사이에 있는 아군을 같은 조건의 빈칸으로 옮깁니다. 마나와 턴을 소모하지 않으며, 비로얄은 이번 턴 이동 마나 -1(최소 0). 도약 후 아군 로얄이 공격받는 수는 금지됩니다.",
            Self::IrregularAmbush => "직전 적 턴에 가로나 세로로 두 칸 이상 직선 이동해 아군의 상하좌우에 멈춘 적을, 폰 계열을 제외한 아군이 통과 칸으로 이동하며 포획할 수 있습니다. 포획 성공 시 쓴 마나의 절반을 올림해 돌려받습니다. 아군 로얄이 공격받는 수는 금지됩니다.",
            Self::DesperationBanner => "전투 시작 시 아군 폰 계열은 앞이 비면 한 칸 전진하고, 모두 자폭을 얻습니다. 포획한 적이 로얄이나 보스가 아니면 함께 제거하고 마나 +1. 적 턴에 얻은 마나는 다음 아군 턴 회복 후 받습니다. 자폭으로 제거한 적은 영입할 수 없습니다.",
            Self::CellDivision => "아군 폰 계열이 적을 포획하면 포획 칸의 앞, 왼쪽, 오른쪽, 뒤 순으로 첫 빈칸에 이동 마나가 0인 임시 폰을 소환합니다. 전투당 최대 네 기. 승진과 강화가 불가능하며 전투가 끝나면 사라집니다.",
            Self::VanguardFrenzy => "전투 시작 시 무작위 아군 폰 계열 최대 세 기에 광란을 부여합니다. 첫 이동부터 연속으로 포획할 때마다 이번 턴에 한해 다음 이동이 무료입니다(최대 두 번). 한 연쇄에서 두 기 이상 처치할 때마다 승리 보상 금화 +5.",
            Self::PhantomReinforcements => "아군 턴 시작에 a1이 빈 횟수가 다섯 번 쌓이면 임시 룩을 소환합니다. 전투 시작부터 비었다면 처음에는 세 번만 필요합니다. 소환 턴의 첫 이동은 무료이며, 전투가 끝나면 사라집니다.",
            Self::DressCode => "일반 전투 시작 시 적 비로얄 나이트·비숍 계열을 무작위로 최대 두 기 추방합니다. 추방한 기물은 영입·추출할 수 없으며, 한 기당 승리 보상 금화 -3(최소 0). 엘리트·보스 전투에서는 발동하지 않습니다.",
            Self::Haste => "아군이 한 턴에 최대 두 번 움직일 수 있습니다.",
            Self::GhostBoots => "전투 시작 시 무작위 아군 하나에 행마권 2.",
            Self::FullyArmed => "모든 아군의 공격력 +1.",
            Self::Pride => "전투 시작 시 아군 로얄 기물의 최대 체력과 공격력 +1.",
            Self::AlekhineMuzzle => "d3 룩, d2 룩, d1 퀸을 포함한 알레킨의 총 프리셋으로 시작. 가장 최근 진형 적용.",
            Self::PalaceFamily => "f1 룩, g1 킹, h1 퀸과 f2·g2·h2 폰을 포함한 프리셋으로 시작. 가장 최근 진형 적용.",
            Self::DevilSugar => "초기 마나와 아군 턴 시작 마나 +2. 전투 시작 시 무작위 아군 비로얄 1기를 제거합니다. 설탕과 함께 보유하면 큰 보너스만 적용됩니다.",
            Self::Sugar => "초기 마나와 아군 턴 시작 마나 +1. 악마의 설탕과 함께 보유하면 큰 보너스만 적용됩니다.",
            Self::Omnipotence => "적 로얄이 아군 마지막 랭크에 도착하면 패배. 아군 로얄 제거만으로는 패배하지 않습니다.",

            Self::SelfDefense => "전투 시작 시 무작위 아군 하나를 보호합니다. 적에게 직접 포획되어 사망하면 포획한 적도 사망합니다.",
            Self::KingsIndian => "다음 전투부터 아군을 킹사이드 피앙케토의 KIA 프리셋으로 배치합니다. 가장 최근에 얻은 시작 진형만 적용됩니다.",
            Self::QueensIndian => "다음 전투부터 아군을 백 진영으로 변환한 b파일 피앙케토의 QID 프리셋으로 배치합니다. 가장 최근에 얻은 시작 진형만 적용됩니다.",
            Self::Hedgehog => "다음 전투부터 아군을 백 진영의 헤지호그 프리셋으로 배치합니다. 가장 최근에 얻은 시작 진형만 적용됩니다.",
            Self::Initiative => "전투마다 적 턴 10회 동안 적의 일반 포획을 막습니다. 아군의 일반 포획이 성공하면 즉시 해제됩니다. 가호로 취소된 포획과 강제 제거에는 유지됩니다.",
            Self::IceCream => "플레이어 턴 시작마다 남은 마나에 3을 더합니다. 전투 종료 시 누적 마나가 초기화됩니다.",
            Self::Reinforcement => "전투 종료 후 죽은 기물 중 하나를 선택해 시작 기물과 초기 상태로 부활시킵니다.",
            Self::CarnivalFlare => "매 전투 시작 시 양 진영의 살아 있는 기물에 식재료를, 아군에게 황충의 축복을 부여합니다.",
            Self::EmptyGoblet => "턴마다 아군의 첫 시체 포획 시 마나 1을 회복합니다.",
            Self::TornMenu => "전투 시작 시 무작위 적 비로얄 하나에 공복을 부여합니다.",
            Self::LastPlate => "전투 종료 시 허기가 악화될 아군 하나를 선택해 이번 악화를 막습니다.",
            Self::GoldenTray => "턴마다 아군의 첫 시체 포획 시 마나 1을 얻습니다.",
            Self::SmilingMask => "전투당 한 번, 아군의 시체 포획 시 적 비로얄 하나의 허기를 한 단계 악화합니다.",
            Self::EternalFeastBell => "전투당 한 번, 아군의 세 번째 시체 포획 시 마나 1을 회복합니다.",
            Self::FireControl => "아군의 사격 명중률이 10%p 증가합니다.",
            Self::BallisticComputer => "기물별로 한 전투에서 두 번째 사격부터 명중률이 10%p 증가합니다.",
            Self::ReconScope => "아군 사격 명중률이 15%p 증가합니다.",
            Self::Silencer => "전투마다 아군의 첫 막히지 않은 사격 명중 시 마나 1을 얻습니다.",
            Self::RecruitmentOffice => "매 전투 시작 시 후방 빈칸에 임시 예비 폰 하나를 배치합니다.",
            Self::AmmunitionLine => "한 턴에 아군 사격이 2회 명중하면 마나 1을 회복합니다. 턴당 한 번입니다.",
            Self::GunMount => "이번 턴 이동하지 않은 아군 기물의 사격 명중률이 15%p 증가합니다.",
            Self::StrawberryIceCream => "살아남은 아군 기물의 체력을 다음 전투에 이월합니다.",
            Self::BlueberryIceCream => "살아남은 아군 기물의 공격력을 다음 전투에 이월합니다.",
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

pub const EXPEDITION_RELICS: &[Relic] = &[
    // Existing 11
    Relic::Sugar,
    Relic::DevilSugar,
    Relic::IceCream,
    Relic::FullyArmed,
    Relic::Pride,
    Relic::StrawberryIceCream,
    Relic::BlueberryIceCream,
    Relic::Reinforcement,
    Relic::SelfDefense,
    Relic::RecruitmentOffice,
    Relic::Initiative,
    // New 8
    Relic::AlekhineBattery,
    Relic::FrontlineLeap,
    Relic::IrregularAmbush,
    Relic::DesperationBanner,
    Relic::CellDivision,
    Relic::VanguardFrenzy,
    Relic::PhantomReinforcements,
    Relic::DressCode,
];

pub const CATALOG_RELICS: &[Relic] = EXPEDITION_RELICS;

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
