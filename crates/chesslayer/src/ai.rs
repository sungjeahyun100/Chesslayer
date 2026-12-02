//! Enemy behavior policies over the same Battle candidates and transitions as live play.
mod dictator;
mod evaluation;
mod search;
mod standard;
#[cfg(test)]
mod tests;

use crate::{battle::GeneratedBattleAction, Battle, BattleAction, Error, Position};
use search::Search;
use standard::Standard;
const WIN: i32 = 1_000_000;

#[derive(Clone, Copy)]
struct Budget {
    nodes: usize,
    turns: u8,
}
impl Budget {
    const NORMAL: Self = Self {
        nodes: 90,
        turns: 2,
    };
    const ELITE: Self = Self {
        nodes: 280,
        turns: 3,
    };
    const BOSS: Self = Self {
        nodes: 800,
        turns: 4,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EnemyPolicy {
    Standard(StandardTier),
    TribalDictator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StandardTier {
    Normal,
    Elite,
    Boss,
}

impl EnemyPolicy {
    pub(crate) fn for_encounter(
        encounter: &crate::Encounter,
        node: crate::map::NodeKind,
        scaling: Option<&crate::content::endless::Scaling>,
    ) -> Self {
        use crate::content::{endless::Modifier, pieces};
        if let Some(policy) = encounter
            .enemies
            .iter()
            .find(|p| p.id == encounter.royal_id)
            .and_then(|p| pieces::definition(p.kind))
            .and_then(|d| d.enemy_policy)
        {
            return policy;
        }
        let tier = if scaling.is_some_and(|s| s.modifiers.contains(&Modifier::TacticalDoctrine)) {
            StandardTier::Boss
        } else {
            match node {
                crate::map::NodeKind::Boss => StandardTier::Boss,
                crate::map::NodeKind::Elite => StandardTier::Elite,
                _ => StandardTier::Normal,
            }
        };
        Self::Standard(tier)
    }
}

impl StandardTier {
    pub(crate) fn choose(
        self,
        battle: &Battle,
        legacy: bool,
    ) -> Result<Option<BattleAction>, Error> {
        let (budget, policy) = match self {
            Self::Normal => (Budget::NORMAL, Standard::Guarded),
            Self::Elite => (Budget::ELITE, Standard::Aggressive),
            Self::Boss => (Budget::BOSS, Standard::Guarded),
        };
        Ok(Search::new(budget, policy, legacy)
            .choose(battle)?
            .map(GeneratedBattleAction::into_action))
    }
}

pub(crate) use dictator::plan as dictator_plan;

trait Policy: Copy {
    fn evaluate(self, battle: &Battle) -> i32;
    fn tactical_value(self, battle: &Battle, action: &BattleAction) -> i32 {
        evaluation::tactical_value(battle, action, false, |_| 10_000)
    }
    fn ordering_score(self, battle: &Battle, action: &BattleAction) -> i32 {
        let priority = match action {
            BattleAction::Move(movement) => movement
                .steps()
                .last()
                .is_some_and(|step| step.transition.is_some()),
            BattleAction::Ability(ability) => {
                ability.copied_kind.is_some() || ability.id.is_native_boss_ability()
            }
        };
        self.tactical_value(battle, action) + i32::from(priority) * 50
    }
    fn can_pass(self, _battle: &Battle) -> bool {
        false
    }
    fn stand_pat(self, battle: &Battle) -> Result<i32, Error> {
        Ok(self.evaluate(battle))
    }
    fn legal(self, battle: &Battle) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
        legal(battle)
    }
    fn fallback<'a>(
        self,
        _battle: &Battle,
        ordered: Vec<GeneratedBattleAction<'a>>,
        _legacy: bool,
    ) -> Result<Option<GeneratedBattleAction<'a>>, Error> {
        Ok(ordered.into_iter().next())
    }
    /// Score each branch from the acting side. Chance branches require an exact search window.
    fn score_outcomes(
        self,
        candidate: &GeneratedBattleAction,
        legacy: bool,
        score: impl FnMut(&Battle, bool) -> Result<Option<i32>, Error>,
    ) -> Result<Option<i32>, Error>;
}

fn legal(battle: &Battle) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
    let mut all = Vec::new();
    for (i, piece) in battle.board.cells().iter().enumerate() {
        if piece.is_some_and(|p| p.owner == battle.turn) {
            all.extend(
                battle.generated_battle_actions(Position::new((i % 8) as i32, (i / 8) as i32))?,
            );
        }
    }
    Ok(all)
}

fn candidates(
    policy: impl Policy,
    battle: &Battle,
    legacy: bool,
) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
    let mut actions = policy.legal(battle)?;
    if legacy {
        actions.retain(|candidate| candidate.action().legacy_action().is_some());
    }
    Ok(actions)
}
