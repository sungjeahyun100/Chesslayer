use super::*;

pub(super) struct EventNode;

impl NodeDefinition for EventNode {
    fn state<'a>(&self, game: &'a Game) -> NodeState<'a> {
        NodeState::Event(&game.nodes.event)
    }

    fn on_enter(&self, game: &mut Game, spec: Option<&NodeSpec>) -> Result<NodeTransition, String> {
        let Some(events) = &game.definition.route.event else {
            return Ok(NodeTransition::Complete);
        };
        if let Some(NodeSpec::Event { kind }) = spec {
            (events.specified)(game, *kind)?;
        } else {
            if game.custom_boss_policy().is_some() {
                game.battle.phase = Phase::Finished;
            }
            (events.random)(game);
        }
        Ok(NodeTransition::Stay)
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        let NodeState::Event(state) = self.state(game) else {
            unreachable!()
        };
        view.event = state.view(game);
    }

    fn available_actions(&self, _game: &Game, view: &Snapshot) -> Vec<&'static str> {
        view.event
            .as_ref()
            .filter(|event| event.choices.iter().any(|choice| !choice.disabled))
            .map_or_else(Vec::new, |_| vec!["event_choice"])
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
        Ok(if game.resolve_event_choice(&choice, instance_id)? {
            NodeTransition::Complete
        } else {
            NodeTransition::Stay
        })
    }
}
