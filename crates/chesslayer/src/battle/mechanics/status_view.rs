use super::*;

/// The board also displays flags and modifiers which live outside PieceStatus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VisibleStatusId {
    Bell,
    Temporary,
    #[serde(untagged)]
    Status(StatusId),
}

#[derive(Clone, Debug, Serialize)]
pub struct VisibleStatus {
    pub id: VisibleStatusId,
    pub stacks: u8,
    pub label: String,
}

impl Battle {
    pub fn visible_statuses(&self, piece_id: PieceId) -> Vec<VisibleStatus> {
        use VisibleStatusId::*;
        let s = self.status(piece_id);
        let mut result = Vec::new();
        let mut add = |id, stacks, label| result.push(VisibleStatus { id, stacks, label });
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
        for (id, active, label) in [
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
