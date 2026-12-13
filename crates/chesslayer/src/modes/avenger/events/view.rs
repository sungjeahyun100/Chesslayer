use super::*;
use crate::content::encounters::{EncounterDefinition, EncounterTier};

pub(crate) fn metadata(kind: EventKind) -> (&'static str, &'static str) {
    match kind {
        EventKind::Ambush => ("엠부쉬", "몬스터가 길을 막았습니다. 기습에 맞서거나 우회할 수 있습니다."),
        EventKind::Roulette => ("룰렛", "50%: 무작위 비로얄 기물 제거. 50%: 무작위 아군 영구 강화. 제거된 기물은 휴식이나 보스 격파로 부활할 수 있습니다."),
        EventKind::LuckyDay => ("운수 좋은 날", "희귀도 가중치 없이 추첨한 서로 다른 카드 중 한 장을 선택하세요."),
        EventKind::UnluckyDay => ("운수 나쁜 날", "다음 손실 중 하나를 선택해야 합니다."),
        EventKind::Hidden => ("히든", "숨겨진 창고, 수상한 계약, 비밀 병기 또는 운명의 반전 중 하나를 발견합니다."),
        EventKind::Supplies => ("보급품 상자", "골드·카드·미보유 유물 중 가능한 보상을 하나 얻습니다."),
        EventKind::Disposal => ("폐기물 처리장", "덱에서 카드 한 장을 무료로 영구 소각합니다."),
        EventKind::RandomBurn => ("무작위 카드 소각", "현재 덱에서 카드 한 장을 무작위로 영구 소각합니다."),
        EventKind::DoubleBurn => ("선택 카드 2장 소각", "덱에서 서로 다른 카드 두 장을 골라 무료로 영구 소각합니다."),
        EventKind::Restaurant => ("작은 식당", "따뜻한 식사로 아군 전체의 지속 허기를 제거합니다."),
        EventKind::Hero(_) => unreachable!("registered Avenger event"),
    }
}

impl From<&EncounterDefinition> for EventBattleView {
    fn from(definition: &EncounterDefinition) -> Self {
        Self {
            id: definition.id,
            index: definition.index,
            name: definition.name,
            description: definition.description,
            floor: definition.floor,
            tier: match definition.tier {
                EncounterTier::Normal => "normal",
                EncounterTier::Elite => "elite",
                EncounterTier::Boss => "boss",
            },
            victory_gold: AMBUSH_GOLD,
            card_min_rarity: AMBUSH_CARD_RARITY,
            max_card_offers: AMBUSH_CARD_OFFERS,
        }
    }
}

pub(super) fn refresh(game: &Game, event: &mut EventView) {
    if event.stage == EventStage::Choosing {
        for choice in &mut event.choices {
            if let Some(id) = choice.card_id {
                choice.disabled |= !game.deck().iter().any(|card| card.id == id);
            }
            choice.offers = game.event_offers(event.kind, event.subtype, choice);
        }
    }
}

impl Game {
    pub(super) fn event_offers(
        &self,
        kind: EventKind,
        subtype: Option<HiddenSubtype>,
        choice: &EventChoiceView,
    ) -> Vec<EventOffer> {
        use EventOfferKind::*;
        let roster = self.battle.player_pieces();
        let catalog = self.battle.piece_catalog();
        let pieces = |ids: &[PieceId]| ids.iter().map(|id| self.event_piece(*id)).collect();
        let piece_loss = |ids: &[PieceId]| PieceLoss {
            pieces: pieces(ids),
        };
        let piece_upgrade = |options: Vec<(PieceId, Vec<PieceType>)>| PieceUpgrade {
            pieces: options
                .into_iter()
                .map(|(id, upgrades)| EventUpgradeCandidate {
                    piece: self.event_piece(id),
                    upgrades: upgrades
                        .into_iter()
                        .map(|kind| EventPieceKind::with_catalog(kind, catalog))
                        .collect(),
                })
                .collect(),
        };
        let relic_gain = |relics: Vec<Relic>| RelicGain {
            relics: relics.into_iter().map(event_relic_view).collect(),
        };
        let card_gain = || CardGain {
            cards: self
                .card_pool()
                .iter()
                .map(|kind| kind.definition())
                .collect(),
        };
        let (conditional, effects) = match (kind, choice.id.as_str()) {
            (EventKind::Ambush, "fight") => (false, vec![Battle]),
            (EventKind::Roulette, _) => (
                true,
                vec![
                    piece_loss(&self.event_nonroyals()),
                    piece_upgrade(self.event_upgrades()),
                ],
            ),
            (EventKind::LuckyDay, _) => (
                false,
                vec![CardGain {
                    cards: choice.card.iter().cloned().collect(),
                }],
            ),
            (EventKind::UnluckyDay, "gold") => (
                false,
                vec![Gold {
                    delta: -i64::from(self.gold.div_ceil(2)),
                }],
            ),
            (EventKind::UnluckyDay, "threshold") => (
                false,
                vec![PieceStatus {
                    status: StatusId::DeathThreshold,
                    pieces: pieces(&self.threshold_candidates()),
                    stacks: 1,
                }],
            ),
            (EventKind::UnluckyDay, "penalty") => (
                false,
                vec![NextBattlePenalty {
                    mana_delta: NEXT_BATTLE_MANA_DELTA,
                    hand_delta: NEXT_BATTLE_HAND_DELTA,
                }],
            ),
            (EventKind::Hidden, "accept") => match subtype.unwrap() {
                HiddenSubtype::HiddenWarehouse => {
                    (false, vec![relic_gain(self.event_relics(Rarity::Common))])
                }
                HiddenSubtype::SuspiciousContract => (
                    false,
                    vec![
                        piece_loss(&self.event_nonroyals()),
                        relic_gain(self.event_relics(Rarity::Epic)),
                    ],
                ),
                HiddenSubtype::SecretWeapon => (false, vec![piece_upgrade(self.event_upgrades())]),
                HiddenSubtype::TwistOfFate => {
                    let mut offers = vec![
                        Gold {
                            delta: FATE_GOLD_LOSS,
                        },
                        Gold {
                            delta: FATE_GOLD_GAIN,
                        },
                    ];
                    if !self.deck().is_empty() {
                        offers.push(CardBurn {
                            cards: self.deck().iter().map(event_card_view).collect(),
                        });
                    }
                    offers.push(card_gain());
                    let removable = self.event_nonroyals();
                    if !removable.is_empty() {
                        offers.push(piece_loss(&removable));
                    }
                    let upgrades = self.event_upgrades();
                    offers.push(if upgrades.is_empty() {
                        Gold {
                            delta: FATE_ROSTER_FALLBACK,
                        }
                    } else {
                        piece_upgrade(upgrades)
                    });
                    (true, offers)
                }
            },
            (EventKind::Supplies, _) => {
                let mut offers = vec![
                    Gold {
                        delta: SUPPLIES_GOLD,
                    },
                    card_gain(),
                ];
                let relics = self.event_relics(Rarity::Common);
                if !relics.is_empty() {
                    offers.push(relic_gain(relics));
                }
                (true, offers)
            }
            (EventKind::Disposal | EventKind::DoubleBurn, _) => (
                false,
                vec![CardBurn {
                    cards: self
                        .deck()
                        .iter()
                        .filter(|card| Some(card.id) == choice.card_id)
                        .map(event_card_view)
                        .collect(),
                }],
            ),
            (EventKind::Restaurant, "eat") => (
                false,
                vec![HungerClear {
                    pieces: roster
                        .iter()
                        .filter(|piece| {
                            piece.saved_status(StatusId::Hunger).is_some()
                                || piece.persistent.contains_key("hunger_worsened")
                        })
                        .map(|piece| EventPiece::with_catalog(piece, catalog))
                        .collect(),
                }],
            ),
            _ => (false, vec![]),
        };
        effects
            .into_iter()
            .map(|effect| EventOffer {
                conditional,
                effect,
            })
            .collect()
    }
}
