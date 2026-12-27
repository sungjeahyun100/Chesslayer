use super::*;

pub(super) struct TreasureNode;

impl NodeDefinition for TreasureNode {
    fn state<'a>(&self, game: &'a Game) -> NodeState<'a> {
        NodeState::Treasure(game.current_node.and_then(|id| {
            let node = &game.map.nodes[id];
            if node.kind == NodeKind::Treasure {
                node.relic
            } else {
                None
            }
        }))
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        let NodeState::Treasure(relic) = self.state(game) else {
            unreachable!()
        };
        view.node_reward = relic.map(|relic| RelicView {
            id: relic,
            rarity: relic.rarity(),
            visual_state: crate::content::relics::RelicVisualState::Passive,
            status: game
                .relics
                .contains(&relic)
                .then(|| "이미 가진 유물입니다. 대신 금화 50을 얻습니다.".into()),
            name: relic.name(),
            description: relic.description(),
        });
    }

    fn on_enter(
        &self,
        game: &mut Game,
        spec: Option<&NodeSpec>,
    ) -> Result<NodeTransition, String> {
        let pinned = matches!(spec, Some(NodeSpec::Treasure { .. }));
        if let Some(id) = game.current_node {
            if game.map.nodes[id].kind == NodeKind::Treasure && !pinned {
                let current = game.map.nodes[id].relic;
                let needs_roll = current.map_or(true, |relic| game.relics.contains(&relic));
                if needs_roll {
                    let pool = game.active_dungeon().map.relic_pool;
                    let has_unowned = pool.iter().any(|relic| !game.relics.contains(relic));
                    if current.is_none() || has_unowned {
                        if let Some(rolled) =
                            rewards::pick_relic_from_pool(pool, &game.relics, &mut game.rng)
                        {
                            game.map.nodes[id].relic = Some(rolled);
                        }
                    }
                }
            }
        }
        game.phase = RunPhase::Treasure;
        game.log("남겨진 보물 · 새로운 힘을 발견했습니다.");
        Ok(NodeTransition::Stay)
    }

    fn available_actions(&self, _game: &Game, _view: &Snapshot) -> Vec<&'static str> {
        vec!["claim_treasure", "skip_treasure"]
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::ClaimTreasure => {
                if game.phase != RunPhase::Treasure {
                    return Err("지금은 보물을 받을 수 없습니다.".into());
                }
                if let NodeState::Treasure(Some(relic)) = self.state(game) {
                    game.grant_relic(relic);
                }
                Ok(NodeTransition::Complete)
            }
            Command::SkipTreasure => {
                if game.phase != RunPhase::Treasure {
                    return Err("지금은 보물방을 떠날 수 없습니다.".into());
                }
                Ok(NodeTransition::CompleteWithLog("보물을 두고 떠났습니다."))
            }
            _ => Err("이 노드에서 실행할 수 없는 행동입니다.".into()),
        }
    }
}
