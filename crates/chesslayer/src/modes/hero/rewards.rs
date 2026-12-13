use super::growth::{
    EXTRACTION, IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, PERFECT_EVOLUTION, PHILOSOPHERS,
};
use crate::game::{CustomReward, Game, Reward, RewardId, RewardOffer};
use crate::game::economy::get_battle_gold;
use crate::map::NodeKind;
use crate::modes::RewardRules;
use crate::{PieceId, PieceType, ENEMY, PLAYER};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeSet;

const ITEM_REWARD: &str = "hero_growth_item";
const RECRUIT_REWARD: &str = "hero_recruit";

pub(super) const RULES: RewardRules = RewardRules {
    victory_gold: |game| {
        game.node_kind().map_or(0, |kind| get_battle_gold(kind, game.floor))
    },
    offers,
    can_claim: |game, offer| match &offer.reward {
        Reward::Custom(reward) if reward.kind == ITEM_REWARD => true,
        Reward::Custom(reward) if reward.kind == RECRUIT_REWARD => !placements(game).is_empty(),
        _ => false,
    },
    claim,
    custom_save: Some(crate::modes::state::CustomRewardCodec {
        export: export_reward,
        restore: restore_reward,
    }),
    ..RewardRules::NONE
};

struct BattleDrops {
    guaranteed: &'static str,
    bonus: &'static str,
    chance: usize,
}

fn drops(kind: Option<NodeKind>) -> Option<BattleDrops> {
    let (guaranteed, bonus, chance) = match kind? {
        NodeKind::Combat => (IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, 30),
        NodeKind::Elite => (PHILOSOPHERS, IMPERFECT_EXTRACTION, 50),
        NodeKind::Boss => (PERFECT_EVOLUTION, EXTRACTION, 30),
        _ => return None,
    };
    Some(BattleDrops {
        guaranteed,
        bonus,
        chance,
    })
}

fn item_offer(game: &Game, id: &str) -> Reward {
    let item = game
        .item_definition(id)
        .expect("registered hero reward item");
    Reward::Custom(CustomReward {
        kind: ITEM_REWARD,
        name: item.name,
        description: item.description,
        image: Some(item.image),
        data: json!({ "item_id": item.id, "quantity": 1 }),
    })
}

fn offers(game: &mut Game) -> Vec<Reward> {
    let Some(drop) = drops(game.node_kind()) else {
        return vec![];
    };
    let mut offers = vec![item_offer(game, drop.guaranteed)];
    if game.rng.index(100) < drop.chance {
        offers.push(item_offer(game, drop.bonus));
    }
    let mut seen = BTreeSet::new();
    for record in game.capture_records() {
        if record.victim_owner != ENEMY
            || record.captor_owner != Some(PLAYER)
            || !seen.insert(record.victim_id)
        {
            continue;
        }
        if let Some(piece) = game.battle.piece_definition(record.victim_kind) {
            offers.push(Reward::Custom(CustomReward {
                kind: RECRUIT_REWARD,
                name: piece.name,
                description: piece.description,
                image: Some(piece.key),
                data: json!({ "piece_kind": piece.kind }),
            }));
        }
    }
    offers
}

fn claim(game: &mut Game, offer: &RewardOffer) -> Result<(), String> {
    let Reward::Custom(reward) = &offer.reward else {
        return Err("영웅 부대의 보상이 아닙니다.".into());
    };
    if reward.kind != ITEM_REWARD {
        return Err("영입 기물을 배치할 칸을 선택하세요.".into());
    }
    let id = reward.data["item_id"]
        .as_str()
        .ok_or("등록되지 않은 소모품 보상입니다.")?;
    game.grant_item(id, 1)?;
    game.log(format!("전투 보상 · {} 1개 획득", reward.name));
    Ok(())
}

#[derive(Clone, Serialize)]
pub struct RecruitPlacement {
    pub cell: usize,
    pub replace_id: Option<PieceId>,
}

pub(super) fn placements(game: &Game) -> Vec<RecruitPlacement> {
    let roster = game.battle.outcome();
    (48..64)
        .filter_map(|cell| {
            let origin = crate::battle_position(cell)?;
            let resident = roster.iter().find(|piece| piece.origin == origin);
            if resident.is_some_and(|piece| game.battle.is_royal_piece(piece.id))
                || roster
                    .iter()
                    .any(|piece| piece.position == Some(origin) && piece.origin != origin)
            {
                return None;
            }
            Some(RecruitPlacement {
                cell,
                replace_id: resident.map(|piece| piece.id),
            })
        })
        .collect()
}

pub(super) fn recruit(
    game: &mut Game,
    offer_id: RewardId,
    cell: usize,
    replace_id: Option<PieceId>,
) -> Result<(), String> {
    game.claim_reward_offer_with(offer_id, |game, offer| {
        let Reward::Custom(reward) = &offer.reward else {
            return Err("영입 보상이 아닙니다.".into());
        };
        if reward.kind != RECRUIT_REWARD {
            return Err("영입 보상이 아닙니다.".into());
        }
        let kind: PieceType = serde_json::from_value(reward.data["piece_kind"].clone())
            .map_err(|_| "영입 기물 정보가 잘못되었습니다.")?;
        super::services::place_recruit(game, kind, cell, replace_id)?;
        game.log(format!("포획 영입 · {}", reward.name));
        Ok(())
    })
}

fn export_reward(reward: &CustomReward) -> Option<crate::save::RewardValue> {
    use crate::save::{piece_key, HeroRewardSave, ItemKey, ItemStack};
    let reward = match reward.kind {
        ITEM_REWARD => Some(HeroRewardSave::GrowthItem(ItemStack {
            id: ItemKey(reward.data["item_id"].as_str().expect("hero item ID").into()),
            quantity: 1,
        })),
        RECRUIT_REWARD => Some(HeroRewardSave::Recruit(piece_key(
            serde_json::from_value(reward.data["piece_kind"].clone()).expect("hero recruit kind"),
        ))),
        _ => None,
    }?;
    Some(crate::save::RewardValue::Hero(reward))
}

fn restore_reward(
    reward: crate::save::RewardValue, ctx: &crate::save::RestoreContext,
) -> Result<CustomReward, crate::save::SaveError> {
    use crate::save::HeroRewardSave;

    let crate::save::RewardValue::Hero(reward) = reward else {
        return Err(ctx.invalid("reward body belongs to a different mode"));
    };
    Ok(match reward {
        HeroRewardSave::GrowthItem(stack) => {
            let item = ctx.field("id").item(&stack.id)?;
            if stack.quantity != 1 {
                return Err(ctx.field("quantity").invalid("hero item reward must contain one item"));
            }
            CustomReward {
                kind: ITEM_REWARD, name: item.name, description: item.description, image: Some(item.image),
                data: json!({ "item_id": item.id, "quantity": stack.quantity }),
            }
        }
        HeroRewardSave::Recruit(key) => {
            let piece = ctx.definition(&key)?;
            CustomReward {
                kind: RECRUIT_REWARD, name: piece.name, description: piece.description, image: Some(piece.key),
                data: json!({ "piece_kind": piece.kind }),
            }
        }
    })
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum HeroRewardSave {
    GrowthItem(crate::save::ItemStack),
    Recruit(crate::save::PieceKey),
}
