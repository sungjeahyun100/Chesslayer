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
        let s = self.status(piece_id);
        let relics = &self.mechanics.relic_state;
        let mut result = Vec::new();
        let mut add = |id, stacks, label| {
            let description = match id {
                Desperation => Some("포획한 적이 로얄이나 보스가 아니면 함께 제거하고 마나 1을 얻습니다. 자폭으로 제거한 적은 영입할 수 없습니다."),
                Frenzy => Some("첫 이동부터 연속으로 포획하면 이번 턴에 최대 두 번까지 다음 이동이 무료입니다. 한 연쇄에서 두 기 이상 처치하면 승리 보상 금화 +5."),
                LeapDiscount => Some("전선 도약으로 이번 턴에 이 기물의 이동 마나가 1 줄어듭니다. 최소 비용은 0입니다."),
                FreeMove => Some("이번 턴에 이 기물의 다음 이동 한 번은 마나를 소모하지 않습니다."),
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
        for (id, active, label) in [
            (Desperation, relics.banner_pawns.contains(&piece_id), "자폭"),
            (Frenzy, relics.frenzy.contains_key(&piece_id), "광란"),
            (LeapDiscount, relics.leap_discount.contains(&piece_id), "이번 턴 이동 마나 -1"),
            (
                FreeMove,
                relics.free_rook == Some(piece_id)
                    || relics.frenzy.get(&piece_id).is_some_and(|&moves| moves > 0),
                "다음 이동 마나 0",
            ),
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
