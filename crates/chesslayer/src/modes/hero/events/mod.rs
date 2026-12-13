//! Hero event registry. Only entry and accepted commands may draw or apply effects.
mod ambush;
mod choices;
mod view;

use super::{growth, services};
use crate::game::nodes::{choice, NodeTransition};
use crate::game::{EventEffect, EventKind, EventResult, EventStage, EventView, Game, RunPhase};
use crate::modes::{state::{EventCodec, EventDuelRules}, EventRules};
use crate::save::{DuelFinish, VisitBody};
pub(super) use choices::{dispatch, Action};
use serde::{Deserialize, Serialize};
pub use view::{HeroEventView, HeroService};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroEventKind {
    HeroRescue,
    HeroEnhancement,
    HeroPrayer,
    HeroShop,
    HeroSacrifice,
    HeroBlacksmith,
    HeroAmbush,
    HeroMinefield,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroCategory {
    Positive,
    Neutral,
    Negative,
}

struct Definition {
    kind: HeroEventKind,
    category: HeroCategory,
    title: &'static str,
    description: &'static str,
    eligible: fn(&Game) -> bool,
    enter: fn(&mut Game) -> Result<HeroService, String>,
}

use HeroCategory::*;
use HeroEventKind::*;

const EVENTS: &[Definition] = &[
    Definition {
        kind: HeroRescue,
        category: Positive,
        title: "구조",
        description: "길을 지나가다가 세 사람이 탈진해 쓰러져 있는 것을 발견했습니다. 구할 수 있는 건 한 사람뿐입니다. 누굴 구하시겠습니까?",
        eligible: |_| true,
        enter: |game| Ok(HeroService::Recruit {
            offers: services::draw_recruit_offers(game).into_iter().map(Into::into).collect(),
            placements: vec![],
            recruited_id: None,
        }),
    },
    Definition {
        kind: HeroEnhancement,
        category: Positive,
        title: "강화의 방",
        description: "'다시 이곳에 올 누군가에게.'라는 쪽지와 함께 모루와 망치, 완전한 강화석이 놓여 있다.",
        eligible: |_| true,
        enter: |game| forge(game, 1),
    },
    Definition {
        kind: HeroPrayer,
        category: Positive,
        title: "기도의 방",
        description: "아직 삶에 미련이 남아 있는 영혼들이 느껴진다...",
        eligible: |_| true,
        enter: |_| Ok(HeroService::Revive { remaining: 1, cost: 0, targets: vec![], revived: vec![] }),
    },
    Definition {
        kind: HeroShop,
        category: Neutral,
        title: "상점",
        description: "상인이 물건을 펼쳐 놓았습니다.",
        eligible: |_| true,
        enter: |game| {
            game.mode_definition().nodes.shop.on_enter(game, None)?;
            Ok(HeroService::Shop)
        },
    },
    Definition {
        kind: HeroSacrifice,
        category: Neutral,
        title: "제물방",
        description: "제물로 바친 기물은 부대에서 영구 제거됩니다.",
        eligible: |_| true,
        enter: |_| Ok(HeroService::Sacrifice {
            stones_per_piece: 1, targets: vec![], sacrificed: vec![], count: 0, stones_gained: 0,
        }),
    },
    Definition {
        kind: HeroBlacksmith,
        category: Neutral,
        title: "대장장이의 방",
        description: "오, 손님이야?",
        eligible: |_| true,
        enter: |game| forge(game, 0),
    },
    Definition {
        kind: HeroAmbush,
        category: Negative,
        title: "앰부쉬",
        description: "기습이다!",
        eligible: has_participant,
        enter: ambush::prepare,
    },
    Definition {
        kind: HeroMinefield,
        category: Negative,
        title: "함정 - 지뢰밭",
        description: "콰아아앙!",
        eligible: has_participant,
        enter: |game| Ok(HeroService::Minefield { target: random_participant(game)? }),
    },
];

impl HeroEventKind {
    pub(crate) fn metadata(self) -> (&'static str, &'static str) {
        let definition = EVENTS
            .iter()
            .find(|entry| entry.kind == self)
            .expect("registered hero event");
        (definition.title, definition.description)
    }
}

pub(super) const RULES: EventRules = EventRules {
    kinds: || {
        EVENTS
            .iter()
            .map(|entry| EventKind::Hero(entry.kind))
            .collect()
    },
    enter,
    refresh: |game, event| {
        if let Some(hero) = &mut event.hero {
            hero.refresh(game, event.stage);
        }
    },
    uses_mode_commands: |event| event.hero.is_some(),
    is_shop: |event| matches!(event.hero.as_ref().map(|hero| &hero.service), Some(HeroService::Shop)),
    save: EventCodec {
        export: |event| VisitBody::Hero(event.hero.as_ref().expect("hero event").export_state()),
        restore: |event, body, ctx| {
            let VisitBody::Hero(body) = body else {
                return Err(ctx.invalid("event body belongs to a different mode"));
            };
            HeroEventView::restore_state(event, body, ctx)
        },
    },
    duel: Some(EventDuelRules {
        export: |instance_id| DuelFinish::HeroAmbush { instance_id },
        restore: ambush::restore,
        finish: ambush::resolve,
    }),
    battle_penalty: None,
    choose: |game, choice, instance_id| {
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
        Ok(true)
    },
};

fn has_participant(game: &Game) -> bool {
    !game.event_nonroyals().is_empty()
}

fn random_participant(game: &mut Game) -> Result<crate::game::EventPiece, String> {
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

fn forge(game: &mut Game, stones: u32) -> Result<HeroService, String> {
    if stones > 0 {
        game.grant_item(growth::PERFECT_EVOLUTION, stones)?;
    }
    Ok(HeroService::Enhance {
        stones_gained: stones,
        targets: vec![],
    })
}

pub(super) fn can_enhance(game: &Game) -> bool {
    game.phase == RunPhase::Event
        && game.event_state().active.as_ref().is_some_and(|event| {
            event.stage == EventStage::Choosing
                && matches!(
                    event.hero.as_ref().map(|hero| &hero.service),
                    Some(HeroService::Enhance { .. })
                )
        })
}

fn enter(game: &mut Game, specified: Option<EventKind>) -> Result<NodeTransition, String> {
    let last = game.event_state().last;
    let candidates: Vec<_> = EVENTS
        .iter()
        .filter(|entry| {
            let kind = EventKind::Hero(entry.kind);
            specified.map_or(Some(kind) != last, |id| id == kind) && (entry.eligible)(game)
        })
        .collect();
    if candidates.is_empty() {
        return Err("등록된 이벤트와 부대의 진입 조건을 확인하세요.".into());
    }
    let definition = candidates[if specified.is_some() {
        0
    } else {
        game.rng.index(candidates.len())
    }];
    let kind = EventKind::Hero(definition.kind);
    let instance_id = game.begin_event(kind);
    let service = (definition.enter)(game)?;
    let choices = if game.phase == RunPhase::Event {
        vec![choice("leave", "원정 경로로 돌아가기", true)]
    } else {
        vec![]
    };

    game.set_active_event(EventView {
        title: definition.title.into(),
        description: definition.description.into(),
        grade: match definition.category {
            Negative => "danger",
            _ => "common",
        },
        choices,
        hero: Some(HeroEventView {
            category: definition.category,
            revision: 0,
            service: service.clone(),
        }),
        ..EventView::new(instance_id, kind)
    });
    match service {
        HeroService::Minefield { target } => {
            let effect = game.lose_event_piece(target.id)?;
            finish(
                game,
                None,
                "지뢰밭에서 아군 기물 1기가 사망했습니다.",
                vec![effect],
            );
        }
        HeroService::Duel {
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

fn finish(game: &mut Game, id: Option<&str>, message: &str, effects: Vec<EventEffect>) {
    game.resolve_event(
        EventResult {
            choice_id: id.map(String::from),
            message: String::new(),
            roulette: None,
            offers: vec![],
            effects,
        },
        message.into(),
    );
}

pub(crate) mod state;
