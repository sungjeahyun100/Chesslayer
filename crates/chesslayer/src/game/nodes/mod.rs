//! The expedition owns traversal. Each registered node definition owns its stage.
use super::*;
use std::{any::Any, sync::Arc};

mod combat;
pub(crate) mod event;
mod rest;
mod shop;
pub(crate) mod spec;
mod treasure;

pub(crate) use event::{choice, continue_choice, EventState};
pub(in crate::game) use spec::node_content;
pub use spec::{
    BattleSpec, CustomActMap, CustomBossPolicy, CustomMapNode, DebugReward, DebugShopOffer,
    DebugShopProduct, NodeSpec,
};

#[derive(Clone, Default)]
pub(super) struct NodeStates {
    pub(super) event: EventState,
    pub(super) duel: Option<EventDuel>,
    pub(super) shop: super::shop::ShopState,
    pub(super) reward: rewards::RewardState,
    pub(super) rest: Option<Arc<RestState>>,
}

/// Rest nodes own their payloads. Transactional Game clones share them until replacement.
pub(crate) type RestState = dyn Any + Send + Sync;

#[derive(Clone)]
pub(super) struct EventDuel {
    pub(super) expedition: std::sync::Arc<Battle>,
    pub(super) round: u32,
    pub(super) ammo: Option<u32>,
    pub(super) instance_id: u32,
}

pub(crate) enum NodeTransition {
    Stay,
    Complete,
    CompleteWithLog(&'static str),
    ContinueReward,
}

#[derive(Clone, Copy)]
pub(crate) enum NodeExit {
    Completed,
    Departed,
    Defeated,
}

pub(crate) enum NodeState<'a> {
    Stateless,
    Combat {
        battle: &'a Battle,
        rewards: &'a rewards::RewardState,
    },
    Shop(&'a super::shop::ShopState),
    Event(&'a EventState),
    Treasure(Option<Relic>),
}

pub(crate) trait NodeDefinition: Sync {
    fn state<'a>(&self, _game: &'a Game) -> NodeState<'a> {
        NodeState::Stateless
    }
    fn on_enter(&self, game: &mut Game, spec: Option<&NodeSpec>) -> Result<NodeTransition, String>;
    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str>;
    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String>;
    fn snapshot(&self, _game: &Game, _view: &mut Snapshot) {}
    fn on_exit(&self, _game: &mut Game, _reason: NodeExit) {}
    fn export_rest_state(&self, _state: Option<&RestState>) -> crate::save::ModeRestSave {
        crate::save::ModeRestSave::empty()
    }
    fn restore_rest_state(
        &self,
        save: crate::save::ModeRestSave,
        ctx: &crate::save::RestoreContext,
    ) -> Result<Option<Arc<RestState>>, crate::save::SaveError> {
        save.validate_unused(ctx)?;
        Ok(None)
    }
}

pub(crate) struct NodeDefinitions {
    pub(crate) combat: &'static dyn NodeDefinition,
    pub(crate) elite: &'static dyn NodeDefinition,
    pub(crate) boss: &'static dyn NodeDefinition,
    pub(crate) rest: &'static dyn NodeDefinition,
    pub(crate) shop: &'static dyn NodeDefinition,
    pub(crate) event: &'static dyn NodeDefinition,
    pub(crate) treasure: &'static dyn NodeDefinition,
    pub(crate) supported: &'static [NodeKind],
}

impl NodeDefinitions {
    pub(crate) const STANDARD: Self = Self {
        combat: &combat::CombatNode,
        elite: &combat::CombatNode,
        boss: &combat::CombatNode,
        rest: &rest::RestNode,
        shop: &shop::ShopNode,
        event: &event::EventNode,
        treasure: &treasure::TreasureNode,
        supported: &[
            NodeKind::Combat,
            NodeKind::Elite,
            NodeKind::Boss,
            NodeKind::Rest,
            NodeKind::Shop,
            NodeKind::Event,
            NodeKind::Treasure,
        ],
    };

    #[cfg(test)]
    pub(crate) const WITHOUT_EVENTS: Self = Self {
        supported: &[
            NodeKind::Combat,
            NodeKind::Elite,
            NodeKind::Boss,
            NodeKind::Rest,
            NodeKind::Shop,
            NodeKind::Treasure,
        ],
        ..Self::STANDARD
    };

    pub(crate) fn supported(&self) -> &'static [NodeKind] {
        self.supported
    }

    fn for_kind(&self, kind: NodeKind) -> &'static dyn NodeDefinition {
        match kind {
            NodeKind::Combat => self.combat,
            NodeKind::Elite => self.elite,
            NodeKind::Boss => self.boss,
            NodeKind::Rest => self.rest,
            NodeKind::Shop => self.shop,
            NodeKind::Event => self.event,
            NodeKind::Treasure => self.treasure,
        }
    }

    fn for_phase(&self, game: &Game) -> Option<&'static dyn NodeDefinition> {
        Some(match game.phase {
            // This also covers simulator battles and event ambushes.
            RunPhase::Combat | RunPhase::Reward => self.combat_stage(game),
            RunPhase::Rest => self.rest,
            RunPhase::Shop => self.shop,
            RunPhase::Event => self.event,
            RunPhase::Treasure => self.treasure,
            _ => return None,
        })
    }

    fn combat_stage(&self, game: &Game) -> &'static dyn NodeDefinition {
        match game.node_kind() {
            Some(NodeKind::Elite) => self.elite,
            Some(NodeKind::Boss) => self.boss,
            _ => self.combat,
        }
    }
}

impl Game {
    pub(crate) fn rest_state<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.nodes.rest.as_deref()?.downcast_ref()
    }

    pub(crate) fn set_rest_state(&mut self, state: impl Any + Send + Sync) {
        self.nodes.rest = Some(Arc::new(state));
    }

    pub(crate) fn clear_rest_state(&mut self) {
        self.nodes.rest = None;
    }

    pub(super) fn prepare_node_command(&mut self, command: &Command) -> Result<(), String> {
        if self.phase == RunPhase::Combat
            && self.battle.is_time_stopped(PLAYER)
            && (matches!(command, Command::ResolveEffect { .. })
                || (self.battle.turn == PLAYER && !matches!(command, Command::EndTurn)))
        {
            return Err("시간정지 중에는 턴 종료만 할 수 있습니다.".into());
        }
        if self.ppongtta_choice_pending() && !matches!(command, Command::ChoosePpongttaPiece { .. })
        {
            return Err("뽕따맛 아이스크림을 적용할 기물을 선택하세요.".into());
        }
        // One dispatch owns one presentation batch. Queries and AI clones never
        // drain or append to the live game's resolved effect records.
        if !matches!(
            command,
            Command::PlayCard { .. }
                | Command::PlayCardSelection { .. }
                | Command::ClaimRewardOffer { .. }
                | Command::ClaimUpgrade { .. }
                | Command::ContinueReward
                | Command::UseItem { .. }
        ) {
            self.battle.combat_events.clear();
        }
        Ok(())
    }

    pub(super) fn dispatch_node(&mut self, command: Command) -> Result<(), String> {
        let node = self
            .definition
            .nodes
            .for_phase(self)
            .ok_or("이 단계에서 실행할 수 없는 행동입니다.")?;
        let transition = node.dispatch(self, command)?;
        self.apply_node_transition(transition)
    }

    pub(super) fn select_node(&mut self, id: usize) -> Result<(), String> {
        if self.phase == RunPhase::Map
            && self.last_cleared_node == Some(id)
            && self.nodes.reward.node == Some(id)
        {
            self.phase = RunPhase::Reward;
            return Ok(());
        }
        if !self.available_nodes().contains(&id) {
            return Err("현재 위치에서 연결된 다음 노드만 선택할 수 있습니다.".into());
        }
        self.exit_node(NodeExit::Departed);
        self.current_node = Some(id);
        self.path.push(id);
        let node = self.definition.nodes.for_kind(self.map.nodes[id].kind);
        let spec = self.node_spec(id).cloned();
        let transition = node.on_enter(self, spec.as_ref())?;
        self.apply_node_transition(transition)
    }

    fn apply_node_transition(&mut self, transition: NodeTransition) -> Result<(), String> {
        match transition {
            NodeTransition::Stay => {}
            NodeTransition::Complete => self.complete_node(),
            NodeTransition::CompleteWithLog(message) => {
                self.complete_node();
                self.log(message);
            }
            NodeTransition::ContinueReward => self.continue_reward()?,
        }
        Ok(())
    }

    pub(super) fn exit_node(&mut self, reason: NodeExit) {
        if let Some(kind) = self.node_kind() {
            self.definition.nodes.for_kind(kind).on_exit(self, reason);
        }
    }

    pub(super) fn project_nodes(&self, view: &mut Snapshot) {
        let definitions = &self.definition.nodes;
        // Keep the existing projections for reward revisits and completed events.
        for node in [
            definitions.combat_stage(self),
            definitions.rest,
            definitions.shop,
            definitions.event,
            definitions.treasure,
        ] {
            node.snapshot(self, view);
        }
        if let Some(node) = definitions.for_phase(self) {
            view.node_actions = node.available_actions(self, view);
        }
    }
}

pub(crate) mod state;
