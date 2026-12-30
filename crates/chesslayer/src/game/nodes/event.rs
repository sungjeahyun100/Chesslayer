//! Expedition events. Only entry and accepted commands may draw or apply effects.
use super::*;

pub(crate) mod ambush;
mod choices;
mod view;

pub use choices::EventAction;
pub use view::*;

use crate::game::roster;

#[derive(Clone, Default)]
pub(crate) struct EventState {
    pub active: Option<EventView>,
    pub last: Option<EventKind>,
    pub(in crate::game) instance_id: u32,
}

impl EventState {
    fn view(&self, game: &Game) -> Option<EventView> {
        let mut event = self.active.clone()?;
        event.refresh(game);
        Some(event)
    }
}

struct Definition {
    kind: EventKind,
    category: EventCategory,
    title: &'static str,
    description: &'static str,
    eligible: fn(&Game) -> bool,
    enter: fn(&mut Game) -> Result<EventService, String>,
}

use EventCategory::*;
use EventKind::*;

const EVENTS: &[Definition] = &[
    Definition {
        kind: Rescue,
        category: Positive,
        title: "구조",
        description: "길을 지나가다가 세 사람이 탈진해 쓰러져 있는 것을 발견했습니다. 구할 수 있는 건 한 사람뿐입니다. 누굴 구하시겠습니까?",
        eligible: |_| true,
        enter: |game| {
            Ok(EventService::Recruit {
                offers: roster::draw_recruit_offers(game)
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                placements: vec![],
                recruited_id: None,
            })
        },
    },
    Definition {
        kind: Enhancement,
        category: Positive,
        title: "강화의 방",
        description: "'다시 이곳에 올 누군가에게.'라는 쪽지와 함께 모루와 망치, 완전한 강화석이 놓여 있다.",
        eligible: |_| true,
        enter: |game| forge(game, 1),
    },
    Definition {
        kind: Prayer,
        category: Positive,
        title: "기도의 방",
        description: "아직 삶에 미련이 남아 있는 영혼들이 느껴진다...",
        eligible: |_| true,
        enter: |_| {
            Ok(EventService::Revive {
                remaining: 1,
                cost: 0,
                targets: vec![],
                revived: vec![],
            })
        },
    },
    Definition {
        kind: Shop,
        category: Neutral,
        title: "상점",
        description: "상인이 물건을 펼쳐 놓았습니다.",
        eligible: |_| true,
        enter: |game| {
            super::shop::ShopNode.on_enter(game, None)?;
            Ok(EventService::Shop)
        },
    },
    Definition {
        kind: Sacrifice,
        category: Neutral,
        title: "제물방",
        description: "제물로 바친 기물은 로스터에서 영구 제거됩니다.",
        eligible: |_| true,
        enter: |_| {
            Ok(EventService::Sacrifice {
                stones_per_piece: 1,
                targets: vec![],
                sacrificed: vec![],
                count: 0,
                stones_gained: 0,
            })
        },
    },
    Definition {
        kind: Blacksmith,
        category: Neutral,
        title: "대장장이의 방",
        description: "오, 손님이야?",
        eligible: |_| true,
        enter: |game| forge(game, 0),
    },
    Definition {
        kind: Ambush,
        category: Negative,
        title: "앰부쉬",
        description: "기습이다!",
        eligible: has_participant,
        enter: ambush::prepare,
    },
    Definition {
        kind: Minefield,
        category: Negative,
        title: "함정 - 지뢰밭",
        description: "콰아아앙!",
        eligible: has_participant,
        enter: |game| {
            Ok(EventService::Minefield {
                target: random_participant(game)?,
            })
        },
    },
];

impl EventKind {
    pub const ALL: &'static [Self] = &[
        Rescue,
        Enhancement,
        Prayer,
        Shop,
        Sacrifice,
        Blacksmith,
        Ambush,
        Minefield,
    ];

    pub(crate) fn metadata(self) -> (&'static str, &'static str) {
        let definition = event_definition(self);
        (definition.title, definition.description)
    }
}

fn event_definition(kind: EventKind) -> &'static Definition {
    EVENTS
        .iter()
        .find(|entry| entry.kind == kind)
        .expect("registered expedition event")
}

pub(super) struct EventNode;

impl NodeDefinition for EventNode {
    fn state<'a>(&self, game: &'a Game) -> NodeState<'a> {
        NodeState::Event(&game.nodes.event)
    }

    fn on_enter(&self, game: &mut Game, spec: Option<&NodeSpec>) -> Result<NodeTransition, String> {
        let specified = match spec {
            Some(NodeSpec::Event { kind }) => Some(*kind),
            _ => None,
        };
        let allowed = EventKind::ALL;
        let last = game.event_state().last;
        let mut candidates: Vec<_> = EVENTS
            .iter()
            .filter(|entry| {
                specified.map_or(
                    allowed.contains(&entry.kind) && Some(entry.kind) != last,
                    |id| id == entry.kind,
                ) && (entry.eligible)(game)
            })
            .collect();
        if candidates.is_empty() && specified.is_none() {
            candidates = EVENTS
                .iter()
                .filter(|entry| allowed.contains(&entry.kind) && (entry.eligible)(game))
                .collect();
        }
        if candidates.is_empty() {
            return Err("등록된 이벤트와 진입 조건을 확인하세요.".into());
        }
        let definition = candidates[if specified.is_some() {
            0
        } else {
            game.rng.index(candidates.len())
        }];
        let instance_id = game.begin_event(definition.kind);
        let service = (definition.enter)(game)?;
        let choices = if game.phase == RunPhase::Event {
            vec![choice("leave", "원정 경로로 돌아가기", true)]
        } else {
            vec![]
        };

        game.set_active_event(EventView {
            instance_id,
            kind: definition.kind,
            category: definition.category,
            stage: EventStage::Choosing,
            title: definition.title.into(),
            description: definition.description.into(),
            grade: match definition.category {
                Negative => "danger",
                _ => "common",
            },
            revision: 0,
            choices,
            service: service.clone(),
            result: None,
        });
        match service {
            EventService::Minefield { target } => {
                let effect = game.lose_event_piece(target.id)?;
                finish(
                    game,
                    None,
                    "지뢰밭에서 아군 기물 1기가 사망했습니다.",
                    vec![effect],
                );
            }
            EventService::Duel {
                participant,
                enemy,
                start_cell,
                ..
            } => {
                ambush::start(game, participant.id, enemy, start_cell)?;
            }
            _ => {}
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
        let mut actions = vec![];
        if let Some(event) = &view.event {
            if event.choices.iter().any(|choice| !choice.disabled) {
                actions.push("event_choice");
            }
            if event.stage == EventStage::Choosing {
                actions.push("event_action");
            }
        }
        actions
    }

    fn on_exit(&self, game: &mut Game, reason: NodeExit) {
        match reason {
            NodeExit::Completed => game.complete_event(),
            NodeExit::Departed => game.clear_event(),
        }
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::EventChoice {
                choice,
                instance_id,
            } => {
                let event = game
                    .event_state()
                    .active
                    .as_ref()
                    .ok_or("이벤트가 없습니다.")?;
                if instance_id != event.instance_id
                    || !event.choices.iter().any(|c| c.id == choice && !c.disabled)
                {
                    return Err("현재 이벤트의 선택지가 아닙니다.".into());
                }
                Ok(NodeTransition::Complete)
            }
            Command::EventAction {
                instance_id,
                revision,
                action,
            } => {
                choices::dispatch(game, instance_id, revision, action)?;
                Ok(NodeTransition::Stay)
            }
            _ => Err("이 노드에서 실행할 수 없는 행동입니다.".into()),
        }
    }
}

pub(crate) fn choice(id: impl ToString, label: impl ToString, enabled: bool) -> EventChoiceView {
    EventChoiceView {
        id: id.to_string(),
        label: label.to_string(),
        disabled: !enabled,
    }
}

pub(crate) fn continue_choice() -> EventChoiceView {
    choice("continue", "원정 경로로 돌아가기", true)
}

fn has_participant(game: &Game) -> bool {
    !game.event_nonroyals().is_empty()
}

fn random_participant(game: &mut Game) -> Result<EventPiece, String> {
    let ids = game.event_nonroyals();
    if ids.is_empty() {
        return Err("생존한 비로얄 기물이 필요합니다.".into());
    }
    let id = ids[game.rng.index(ids.len())];
    Ok(game
        .battle
        .player_pieces()
        .iter()
        .find(|p| p.id == id)
        .unwrap()
        .into())
}

fn forge(game: &mut Game, stones: u32) -> Result<EventService, String> {
    if stones > 0 {
        game.grant_item(crate::game::economy::PERFECT_EVOLUTION, stones)?;
    }
    Ok(EventService::Enhance {
        remaining: 1,
        stones_gained: stones,
        targets: vec![],
    })
}

pub(crate) fn can_use_enhance_service(game: &Game) -> bool {
    game.phase == RunPhase::Event
        && game.event_state().active.as_ref().is_some_and(|event| {
            event.stage == EventStage::Choosing
                && matches!(event.service, EventService::Enhance { .. })
        })
}

pub(crate) fn can_enhance(game: &Game) -> bool {
    game.phase == RunPhase::Event
        && game.event_state().active.as_ref().is_some_and(|event| {
            event.stage == EventStage::Choosing
                && matches!(event.service, EventService::Enhance { remaining, .. } if remaining > 0)
        })
}

fn finish(game: &mut Game, id: Option<&str>, message: &str, effects: Vec<EventEffect>) {
    game.resolve_event(
        EventResult {
            choice_id: id.map(String::from),
            message: String::new(),
            effects,
        },
        message.into(),
    );
}

impl Game {
    pub(in crate::game) fn finish_event_duel(
        &mut self,
        instance_id: u32,
        victory: bool,
    ) -> Result<(), String> {
        if self.event_state().active.as_ref().map(|event| event.instance_id) != Some(instance_id) {
            return Err("앰부쉬 전투 정보가 없습니다.".into());
        }
        ambush::resolve(self, victory)
    }

    pub(crate) fn event_state(&self) -> &EventState {
        &self.nodes.event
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
        let before = EventPiece::with_catalog(piece, pieces::registry());
        piece.position = None;
        piece.moved = false;
        let after = EventPiece::with_catalog(piece, pieces::registry());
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
