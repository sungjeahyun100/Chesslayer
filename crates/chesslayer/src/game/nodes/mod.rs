//! The expedition owns traversal. Each node definition owns its stage.
use super::*;

mod combat;
pub(crate) mod event;
pub(crate) mod rest;
pub(crate) mod shop;
pub(crate) mod spec;
mod treasure;

pub(crate) use event::EventState;
pub(in crate::game) use spec::node_content;
pub use spec::{
    BattleSpec, CustomEncounterSpec, DebugCellEffect, DebugEnemyPiece, CustomActMap, CustomBossPolicy, CustomMapNode, DebugReward, DebugShopOffer,
    DebugShopProduct, NodeSpec,
};

#[derive(Clone, Default)]
pub(super) struct NodeStates {
    pub(super) event: EventState,
    pub(super) duel: Option<EventDuel>,
    pub(super) shop: super::shop::ShopState,
    pub(super) reward: rewards::RewardState,
    pub(super) rest: Option<rest::RestVisitState>,
}

#[derive(Clone)]
pub(super) struct EventDuel {
    pub(super) expedition: std::sync::Arc<Battle>,
    pub(super) round: u32,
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
}

pub(crate) enum NodeState<'a> {
    Stateless,
    Combat { battle: &'a Battle },
    Shop,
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
}

pub(crate) const SUPPORTED_NODES: &[NodeKind] = &[
    NodeKind::Combat,
    NodeKind::Elite,
    NodeKind::Boss,
    NodeKind::Rest,
    NodeKind::Shop,
    NodeKind::Event,
    NodeKind::Treasure,
];

fn for_kind(kind: NodeKind) -> &'static dyn NodeDefinition {
    match kind {
        NodeKind::Combat | NodeKind::Elite | NodeKind::Boss => &combat::CombatNode,
        NodeKind::Rest => &rest::RestNode,
        NodeKind::Shop => &shop::ShopNode,
        NodeKind::Event => &event::EventNode,
        NodeKind::Treasure => &treasure::TreasureNode,
    }
}

fn for_phase(game: &Game) -> Option<&'static dyn NodeDefinition> {
    Some(match game.phase {
        // This also covers simulator battles and event duels.
        RunPhase::Combat | RunPhase::Reward => &combat::CombatNode,
        RunPhase::Rest => &rest::RestNode,
        RunPhase::Shop => &shop::ShopNode,
        RunPhase::Event => &event::EventNode,
        RunPhase::Treasure => &treasure::TreasureNode,
        _ => return None,
    })
}

impl Game {
    pub(super) fn prepare_node_command(&mut self, command: &Command) -> Result<(), String> {
        if self.phase == RunPhase::Combat
            && self.battle.is_time_stopped(PLAYER)
            && (matches!(command, Command::ResolveEffect { .. })
                || (self.battle.turn == PLAYER && !matches!(command, Command::EndTurn)))
        {
            return Err("시간정지 중에는 턴 종료만 할 수 있습니다.".into());
        }
        // One dispatch owns one presentation batch. Queries and AI clones never
        // drain or append to the live game's resolved effect records.
        if !matches!(
            command,
            Command::ClaimRewardOffer { .. }
                | Command::Recruit { .. }
                | Command::ContinueReward
                | Command::UseItem { .. }
        ) {
            self.battle.combat_events.clear();
        }
        Ok(())
    }

    pub(super) fn dispatch_node(&mut self, command: Command) -> Result<(), String> {
        let node = for_phase(self).ok_or("이 단계에서 실행할 수 없는 행동입니다.")?;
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
        let node = for_kind(self.map.nodes[id].kind);
        let spec = self.node_spec(id).cloned();
        let transition = node.on_enter(self, spec.as_ref())?;
        self.apply_node_transition(transition)
    }

    pub(super) fn apply_node_transition(&mut self, transition: NodeTransition) -> Result<(), String> {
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
        self.battle_undo_stack.clear();
        self.battle_start_checkpoint = None;
        if let Some(kind) = self.node_kind() {
            for_kind(kind).on_exit(self, reason);
        }
    }

    pub(super) fn project_nodes(&self, view: &mut Snapshot) {
        // Keep the existing projections for reward revisits and completed events.
        for node in [
            &combat::CombatNode as &dyn NodeDefinition,
            &rest::RestNode,
            &shop::ShopNode,
            &event::EventNode,
            &treasure::TreasureNode,
        ] {
            node.snapshot(self, view);
        }
        if let Some(node) = for_phase(self) {
            view.node_actions = node.available_actions(self, view);
        }
    }
}

pub(crate) mod state;
