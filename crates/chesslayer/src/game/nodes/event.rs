use super::*;

mod view;
pub use view::*;

#[derive(Clone, Default)]
pub(crate) struct EventState {
    pub active: Option<EventView>,
    pub last: Option<EventKind>,
    pub ambushed: bool,
    pub ambush_combat: bool,
    pub next_battle_penalty: bool,
    pub(in crate::game) instance_id: u32,
    pub(crate) ambush_rng_after_draw: Option<Rng>,
}

impl EventState {
    fn view(&self, game: &Game) -> Option<EventView> {
        let mut event = self.active.clone()?;
        if let Some(rules) = &game.definition.route.event {
            (rules.refresh)(game, &mut event);
        }
        Some(event)
    }
}

pub(super) struct EventNode;

impl NodeDefinition for EventNode {
    fn state<'a>(&self, game: &'a Game) -> NodeState<'a> {
        NodeState::Event(&game.nodes.event)
    }

    fn on_enter(&self, game: &mut Game, spec: Option<&NodeSpec>) -> Result<NodeTransition, String> {
        let Some(events) = &game.definition.route.event else {
            return Ok(NodeTransition::Complete);
        };
        let specified = match spec {
            Some(NodeSpec::Event { kind }) => Some(*kind),
            _ => None,
        };
        (events.enter)(game, specified)
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        let NodeState::Event(state) = self.state(game) else {
            unreachable!()
        };
        view.event = state.view(game);
    }

    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str> {
        let mut actions = vec![];
        if let Some(event) = &view.event {
            if event.choices.iter().any(|choice| !choice.disabled) {
                actions.push("event_choice");
            }
            if event.stage == EventStage::Choosing && game.event_uses_mode_commands(event) {
                actions.push("mode");
            }
        }
        actions
    }

    fn on_exit(&self, game: &mut Game, reason: NodeExit) {
        match reason {
            NodeExit::Completed => game.complete_event(),
            NodeExit::Departed => game.clear_event(),
            NodeExit::Defeated => {}
        }
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        let Command::EventChoice {
            choice,
            instance_id,
        } = command
        else {
            return Err("이 노드에서 실행할 수 없는 행동입니다.".into());
        };
        let rules = game
            .definition
            .route
            .event
            .as_ref()
            .ok_or("등록된 이벤트가 없습니다.")?;
        Ok(if (rules.choose)(game, &choice, instance_id)? {
            NodeTransition::Complete
        } else {
            NodeTransition::Stay
        })
    }
}

pub(crate) fn choice(id: impl ToString, label: impl ToString, enabled: bool) -> EventChoiceView {
    EventChoiceView {
        id: id.to_string(),
        label: label.to_string(),
        disabled: !enabled,
        card: None,
        card_id: None,
        offers: vec![],
    }
}

pub(crate) fn continue_choice() -> EventChoiceView {
    choice("continue", "원정 경로로 돌아가기", true)
}

impl Game {
    pub(in crate::game) fn event_uses_mode_commands(&self, event: &EventView) -> bool {
        self.definition
            .route
            .event
            .as_ref()
            .is_some_and(|rules| (rules.uses_mode_commands)(event))
    }

    pub(in crate::game) fn finish_event_duel(
        &mut self,
        instance_id: u32,
        victory: bool,
    ) -> Result<(), String> {
        if self.event_state().active.as_ref().map(|event| event.instance_id) != Some(instance_id) {
            return Err("앰부쉬 전투 정보가 없습니다.".into());
        }
        let rules = self.definition.event_duel_rules()
            .ok_or("앰부쉬 전투 정보가 없습니다.")?;
        (rules.finish)(self, victory)
    }

    pub(crate) fn event_state(&self) -> &EventState {
        &self.nodes.event
    }

    pub(crate) fn event_state_mut(&mut self) -> &mut EventState {
        &mut self.nodes.event
    }

    pub(crate) fn start_event_encounter(&mut self, encounter: usize) -> Result<(), String> {
        let node = self.current_node.ok_or("이벤트 노드가 아닙니다.")?;
        self.map.nodes[node].encounter = Some(encounter);
        self.start_battle()
    }

    pub(in crate::game) fn event_view(&self) -> Option<EventView> {
        self.nodes.event.view(self)
    }

    pub(crate) fn set_active_event(&mut self, event: EventView) {
        self.nodes.event.active = Some(event);
    }

    pub(crate) fn active_event_mut(&mut self) -> &mut EventView {
        self.nodes.event.active.as_mut().expect("active event")
    }

    pub(crate) fn begin_event(&mut self, kind: EventKind) -> u32 {
        self.clear_event();
        self.nodes.event.instance_id += 1;
        self.nodes.event.last = Some(kind);
        self.phase = RunPhase::Event;
        self.nodes.event.instance_id
    }

    pub(crate) fn lose_event_piece(&mut self, id: PieceId) -> Result<EventEffect, String> {
        let mut roster = self.battle.outcome();
        let piece = roster
            .iter_mut()
            .find(|p| p.id == id && p.position.is_some() && !self.battle.is_royal_piece(id))
            .ok_or("생존한 비로얄 아군을 선택하세요.")?;
        let before = EventPiece::with_catalog(piece, self.battle.piece_catalog());
        piece.position = None;
        piece.moved = false;
        let after = EventPiece::with_catalog(piece, self.battle.piece_catalog());
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        Ok(EventEffect::PieceLoss { before, after })
    }

    pub(crate) fn event_nonroyals(&self) -> Vec<PieceId> {
        self.battle
            .player_pieces()
            .iter()
            .filter(|p| p.position.is_some() && !self.battle.is_royal_piece(p.id))
            .map(|p| p.id)
            .collect()
    }
    pub(in crate::game) fn clear_event(&mut self) {
        self.nodes.event.active = None;
        self.nodes.event.ambush_rng_after_draw = None;
    }

    pub(in crate::game) fn complete_event(&mut self) {
        if let Some(event) = &mut self.nodes.event.active {
            event.stage = EventStage::Completed;
            event.choices.clear();
        }
    }

    pub(crate) fn resolve_event(&mut self, mut result: EventResult, message: String) {
        self.log(message.clone());
        result.message = message;
        let view = self.nodes.event.active.as_mut().unwrap();
        view.stage = EventStage::Resolved;
        view.result = Some(result);
        view.choices = vec![continue_choice()];
    }
}

pub(crate) mod state;
