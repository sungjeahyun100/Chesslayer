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
use search::Search;
use standard::Standard;
pub(crate) use intent::{plan_intents, EnemyIntent, IntentPolicy, IntentSeed, IntentSlot};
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
        nodes: 2_400,
        turns: 5,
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
        catalog: &crate::content::pieces::PieceCatalog,
    ) -> Self {
        if let Some(policy) = encounter
            .enemies
            .iter()
            .find(|p| p.id == encounter.royal_id)
            .and_then(|p| catalog.definition(p.kind))
            .and_then(|d| d.enemy_policy)
        {
            return policy;
        }
        let tier = match node {
            crate::map::NodeKind::Boss => StandardTier::Boss,
            crate::map::NodeKind::Elite => StandardTier::Elite,
            _ => StandardTier::Normal,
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

    #[cfg(test)]
    pub(crate) fn choose(self, battle: &Battle) -> Result<Option<BattleAction>, Error> {
        self.choose_for_turn(battle, false, None)
    }

    pub(crate) fn diagnose(
        self,
        battle: &Battle,
        revive_after_player_win: bool,
        intents: Option<&[IntentSlot]>,
    ) -> Result<serde_json::Value, Error> {
        let evaluation = evaluation::Evaluation::new(battle, revive_after_player_win, self);
        let policy = Standard::new(&evaluation);
        let mut search = Search::new(self.budget(), policy);
        search.enable_diagnostics();
        #[cfg(not(target_arch = "wasm32"))]
        let started = std::time::Instant::now();
        let selected = search.choose_for_turn(battle, intents)?;
        #[cfg(not(target_arch = "wasm32"))]
        let elapsed_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
        #[cfg(target_arch = "wasm32")]
        let elapsed_ms = Option::<f64>::None;
        let position = policy.breakdown(battle, None)?;
        Ok(serde_json::json!({
            "policy": "standard",
            "intent": intents.and_then(|slots| slots.first()).map(|slot| slot.intent),
            "selected": selected.as_ref().map(|action| diagnostic_action(action.action())),
            "position": position,
            "position_score": position.total(),
            "search": search.diagnostics(),
            "elapsed_ms": elapsed_ms,
        }))
    }

    pub(crate) fn choose_for_turn(
        self,
        battle: &Battle,
        revive_after_player_win: bool,
        intents: Option<&[IntentSlot]>,
    ) -> Result<Option<BattleAction>, Error> {
        let evaluation = evaluation::Evaluation::new(battle, revive_after_player_win, self);
        Search::new(self.budget(), Standard::new(&evaluation))
            .choose_for_turn(battle, intents)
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

pub(crate) fn is_immediate_enemy_win(candidate: &GeneratedBattleAction<'_>) -> Result<bool, Error> {
    let battle = candidate.battle();
    if battle.turn != crate::battle::ENEMY || battle.is_time_stopped(crate::battle::ENEMY) {
        return Ok(false);
    }
    if matches!(
        candidate.action(),
        BattleAction::Ability(ability) if ability.id == crate::ActiveAbilityId::BossShot
    ) {
        let (outcomes, exact) = dictator::action_outcomes(candidate)?;
        return Ok(exact
            && !outcomes.is_empty()
            && outcomes
                .iter()
                .all(|(next, _)| matches!(next.result, crate::GameResult::Win { winner: crate::battle::ENEMY, .. })));
    }
    if battle
        .battle_action_hit_chance(candidate.action())
        .is_some_and(|chance| chance < 100)
    {
        return Ok(false);
    }
    let mut first = candidate.project(None, None, 0)?;
    if !matches!(first.result, crate::GameResult::Win { winner: crate::battle::ENEMY, .. }) {
        return Ok(false);
    }
    let arity = first.take_search_random_arity().unwrap_or(1);
    for sample in 1..arity {
        let mut branch = candidate.project(None, None, sample)?;
        branch.take_search_random_arity();
        if !matches!(branch.result, crate::GameResult::Win { winner: crate::battle::ENEMY, .. }) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) fn legal(battle: &Battle) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
    let mut all = Vec::new();
    let fog = battle.fog_for(battle.turn);
    for (i, piece) in battle.board.cells().iter().enumerate() {
        if piece.is_some_and(|p| p.owner == battle.turn) {
            let from = battle.board.position(i).ok_or(Error::IllegalAction)?;
            all.extend(battle.generated_battle_actions(from)?.into_iter().filter(|candidate| {
                match candidate.action() {
                    // Movement can enter a square without selecting its occupant.
                    BattleAction::Move(_) => true,
                    BattleAction::Ability(action) => action.targets.iter().all(|&at| !fog.hides_cell(at)),
                }
            }));
        }
    }
    Ok(all)
}

pub(crate) mod state;
