//! Enemy behavior policies over the same Battle candidates and transitions as live play.
mod analysis;
#[cfg(test)]
mod attrition_tests;
mod dictator;
mod evaluation;
pub(crate) mod intent;
mod search;
mod standard;
#[cfg(test)]
mod tests;

use crate::{battle::GeneratedBattleAction, Battle, BattleAction, Error};
#[cfg(test)]
use crate::Position;
use search::{ActionRank, Search};
use standard::{Classic, Standard};
pub use intent::EnemyIntent;
pub(crate) use intent::{announce, IntentPolicy, IntentSeed, IntentSlot};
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
    pub(crate) fn tier(self) -> StandardTier {
        match self {
            Self::Standard(tier) => tier,
            Self::TribalDictator => StandardTier::Boss,
        }
    }

    pub(crate) fn for_encounter(
        encounter: &crate::Encounter,
        node: crate::map::NodeKind,
        scaling: Option<&crate::content::endless::Scaling>,
        catalog: &crate::content::pieces::PieceCatalog,
    ) -> Self {
        use crate::content::endless::Modifier;
        if let Some(policy) = encounter
            .enemies
            .iter()
            .find(|p| p.id == encounter.royal_id)
            .and_then(|p| catalog.definition(p.kind))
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
    fn budget(self) -> Budget {
        match self {
            Self::Normal => Budget::NORMAL,
            Self::Elite => Budget::ELITE,
            Self::Boss => Budget::BOSS,
        }
    }

    pub(crate) fn choose(
        self,
        battle: &Battle,
        legacy: bool,
        revive_after_player_win: bool,
    ) -> Result<Option<BattleAction>, Error> {
        let choice = if legacy {
            // Unselected historical commands must reproduce their original move.
            let policy = Classic {
                guarded: self != Self::Elite,
            };
            Search::new(self.budget(), policy, true).choose(battle)?
        } else {
            let evaluation = evaluation::Evaluation::new(battle, revive_after_player_win);
            Search::new(self.budget(), Standard::new(&evaluation), false).choose(battle)?
        };
        Ok(choice.map(GeneratedBattleAction::into_action))
    }

    pub(crate) fn diagnose(
        self,
        battle: &Battle,
        revive_after_player_win: bool,
        intents: &[IntentSlot],
    ) -> Result<serde_json::Value, Error> {
        let evaluation = evaluation::Evaluation::new(battle, revive_after_player_win);
        let policy = Standard::new(&evaluation);
        let mut search = Search::new(self.budget(), policy, false);
        search.enable_diagnostics();
        #[cfg(not(target_arch = "wasm32"))]
        let started = std::time::Instant::now();
        let selected = search.choose_intended(battle, intents)?;
        #[cfg(not(target_arch = "wasm32"))]
        let elapsed_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
        #[cfg(target_arch = "wasm32")]
        let elapsed_ms = Option::<f64>::None;
        let position = policy.breakdown(battle, None)?;
        Ok(serde_json::json!({
            "policy": "standard",
            "intent": intents.first().map(|slot| slot.intent),
            "selected": selected.as_ref().map(|action| diagnostic_action(action.action())),
            "position": position,
            "position_score": position.total(),
            "search": search.diagnostics(),
            "elapsed_ms": elapsed_ms,
        }))
    }

    pub(crate) fn choose_intended(
        self,
        battle: &Battle,
        revive_after_player_win: bool,
        intents: &[IntentSlot],
    ) -> Result<Option<BattleAction>, Error> {
        let evaluation = evaluation::Evaluation::new(battle, revive_after_player_win);
        Search::new(self.budget(), Standard::new(&evaluation), false)
            .choose_intended(battle, intents)
            .map(|choice| choice.map(GeneratedBattleAction::into_action))
    }
}

pub(crate) fn diagnostic_action(action: &BattleAction) -> serde_json::Value {
    let square = crate::battle_cell;
    match action {
        BattleAction::Move(movement) => serde_json::json!({
            "type": "move",
            "steps": movement.steps().map(|step| serde_json::json!({
                "from": square(step.from), "to": square(step.move_to), "target": square(step.take),
                "effect": format!("{:?}", step.effect), "transition": step.transition,
            })).collect::<Vec<_>>(),
        }),
        BattleAction::Ability(ability) => serde_json::json!({
            "type": "ability", "from": square(ability.from), "ability": ability.id,
            "targets": ability.targets.iter().copied().map(square).collect::<Vec<_>>(),
            "copied_kind": ability.copied_kind,
        }),
    }
}

pub(crate) use dictator::plan as dictator_plan;

trait Policy: Copy {
    fn evaluate(self, battle: &Battle) -> i32;
    fn uses_classic_quiescence(self) -> bool {
        true
    }
    fn pass_if_empty(self) -> bool {
        false
    }
    fn stop_after_depth(self, score: i32) -> bool {
        score >= WIN - 100
    }
    fn rank_root(
        self,
        _actions: &[GeneratedBattleAction<'_>],
    ) -> Result<Option<Vec<ActionRank>>, Error> {
        Ok(None)
    }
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

pub(crate) fn legal(battle: &Battle) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
    let mut all = Vec::new();
    for (i, piece) in battle.board.cells().iter().enumerate() {
        if piece.is_some_and(|p| p.owner == battle.turn) {
            let from = battle.board.position(i).ok_or(Error::IllegalAction)?;
            all.extend(battle.generated_battle_actions(from)?);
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
