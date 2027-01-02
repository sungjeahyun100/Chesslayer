use super::*;

/// The board also displays flags and modifiers which live outside PieceStatus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VisibleStatusId {
    Bell,
    Temporary,
    Desperation,
    Frenzy,
    LeapDiscount,
    FreeMove,
    #[serde(untagged)]
    Status(StatusId),
}

#[derive(Clone, Debug, Serialize)]
pub struct VisibleStatus {
    pub id: VisibleStatusId,
    pub stacks: u8,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<&'static str>,
}

impl Battle {
    pub fn visible_statuses(&self, piece_id: PieceId) -> Vec<VisibleStatus> {
        use VisibleStatusId::*;
        use crate::content::compendium::statuses;
        let s = self.status(piece_id);
        let relics = &self.mechanics.relic_state;
        let mut result = Vec::new();
        let mut add = |id, stacks, label| {
            let description = match id {
                Desperation => Some(statuses::DESPERATION.effect),
                Frenzy => Some(statuses::FRENZY.effect),
                LeapDiscount => Some(statuses::LEAP_DISCOUNT.effect),
                FreeMove => Some(statuses::FREE_MOVE.effect),
                Temporary if relics.split_pawns.contains(&piece_id) => Some("세포 분열로 소환된 폰입니다. 이동 마나가 0이며 승진과 강화가 불가능합니다. 전투 종료 시 사라집니다."),
                Temporary if relics.phantom_rooks.contains(&piece_id) => Some("환각의 증원으로 소환된 룩입니다. 승진과 강화가 불가능하며 전투 종료 시 사라집니다."),
                _ => None,
            };
            result.push(VisibleStatus { id, stacks, label, description });
        };
        if s.ingredient {
            add(Status(StatusId::Ingredient), 1, "식재료".into());
        }
        if s.blessing {
            add(Status(StatusId::Blessing), 1, "황충의 축복".into());
        }
        if s.hunger > 0 {
            let stacks = s.hunger.min(3);
            add(
                Status(StatusId::Hunger),
                stacks,
                ["공복", "굶주림", "기아"][usize::from(stacks - 1)].into(),
            );
        }
        for (id, count, label) in [
            (StatusId::Madness, s.madness, "광기"),
            (StatusId::Guilt, s.guilt, "죄책감"),
            (StatusId::Weakness, s.weakness, "약화"),
            (StatusId::Incapacitated, s.incapacitated, "전투불능"),
            (StatusId::Pest, s.pest, "페스트"),
            (StatusId::CorpseBags, s.corpse_bags, "시체자루"),
        ] {
            if count > 0 {
                add(Status(id), count, format!("{label} {count}"));
            }
        }
        let free_moves = self.free_moves(piece_id);
        if free_moves > 0 {
            add(FreeMove, free_moves, format!("무료 이동 {free_moves}회"));
        }
        for (id, active, label) in [
            (Desperation, relics.banner_pawns.contains(&piece_id), "자폭"),
            (Frenzy, relics.frenzy.contains_key(&piece_id), "광란"),
            (LeapDiscount, relics.leap_discount.contains(&piece_id), "이번 턴 이동 마나 -1"),
            (Status(StatusId::Explosive), s.explosive, "폭발물"),
            (
                Status(StatusId::Arbiter),
                s.arbiter,
                crate::content::statuses::ARBITER_LABEL,
            ),
            (Status(StatusId::Excited), s.excited, "흥분"),
            (Status(StatusId::Dining), s.dining, "식사의 예법"),
            (
                Status(StatusId::DeathThreshold),
                s.death_threshold,
                "죽음의 문턱",
            ),
            (
                Bell,
                self.mechanics.bell_targets.contains(&Some(piece_id)),
                "다음 수 만찬의 종소리",
            ),
            (
                Temporary,
                self.mechanics.temporary_pieces.contains(&piece_id),
                "임시 기물",
            ),
        ] {
            if active {
                add(id, 1, label.into());
            }
        }
        result
    }
}
