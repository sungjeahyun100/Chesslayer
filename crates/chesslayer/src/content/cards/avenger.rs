use super::*;
use crate::{
    cards::CardResourceEffect::*, classification, content::pieces, game::engine_error,
    EffectCommand, Piece, PieceClass, Position, StatusChange, StatusId, ENEMY, KING, PAWN, PLAYER,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}
pub const ALL: &[CardKind] = &[
    CardKind::PawnOrder,
    CardKind::MinorOrder,
    CardKind::MajorOrder,
    CardKind::Castling,
    CardKind::MindControl,
    CardKind::Exile,
    CardKind::Revolution,
    CardKind::RoyalRevolution,
    CardKind::Aerobics,
    CardKind::Anaerobics,
    CardKind::SwapStats,
    CardKind::BadHand,
    CardKind::PotOfGreed,
    CardKind::Optimize,
    CardKind::Overestimate,
    CardKind::Steroids,
    CardKind::FullArmor,
    CardKind::AlekhineGun,
    CardKind::MakeBaby,
    CardKind::BloodOffering,
    CardKind::WealthOffering,
    CardKind::Bounty,
    CardKind::TacticalMove,
    CardKind::AvengerLimiter,
    CardKind::Divinity,
    CardKind::Scp500,
    CardKind::ClaudeOptimize,
    CardKind::AllCharge,
    CardKind::DisarmAll,
    CardKind::BabyRank,
    CardKind::GunBarrage,
    CardKind::ComeHere,
    CardKind::Interference,
    CardKind::AbsoluteAuthority,
    CardKind::AuthoritarianOrder,
    CardKind::SpiritBomb,
    CardKind::AllArmed,
    CardKind::SupplySupport,
    CardKind::Gambeson,
    CardKind::Anarchist,
    CardKind::Elitist,
    CardKind::NerveSeverance,
    CardKind::StandInHeaven,
    CardKind::Adrenaline,
];
pub const REWARD_POOL: &[CardKind] = &[
    CardKind::Divinity,
    CardKind::Castling,
    CardKind::MindControl,
    CardKind::Exile,
    CardKind::Revolution,
    CardKind::RoyalRevolution,
    CardKind::Aerobics,
    CardKind::Anaerobics,
    CardKind::SwapStats,
    CardKind::BadHand,
    CardKind::PotOfGreed,
    CardKind::Optimize,
    CardKind::Overestimate,
    CardKind::Steroids,
    CardKind::FullArmor,
    CardKind::AlekhineGun,
    CardKind::MakeBaby,
    CardKind::BloodOffering,
    CardKind::WealthOffering,
    CardKind::Bounty,
    CardKind::TacticalMove,
    CardKind::AvengerLimiter,
    CardKind::Scp500,
    CardKind::ClaudeOptimize,
    CardKind::AllCharge,
    CardKind::DisarmAll,
    CardKind::BabyRank,
    CardKind::GunBarrage,
    CardKind::ComeHere,
    CardKind::Interference,
    CardKind::AbsoluteAuthority,
    CardKind::AuthoritarianOrder,
    CardKind::SpiritBomb,
    CardKind::AllArmed,
    CardKind::SupplySupport,
    CardKind::Gambeson,
    CardKind::Anarchist,
    CardKind::Elitist,
    CardKind::NerveSeverance,
    CardKind::StandInHeaven,
    CardKind::Adrenaline,
];
pub(crate) const LEGACY_REWARD_POOL: &[CardKind] = REWARD_POOL.split_at(REWARD_POOL.len() - 7).0;
pub fn definition(kind: CardKind) -> CardDefinition {
    use CardKind::*;
    use Rarity::*;

    let card = |name, cost, description, rarity, effect: CardEffect| {
        let mut definition = CardDefinition::new(kind, name, cost, description, effect);
        definition.rarity = rarity;
        definition
    };
    match kind {
        PawnOrder => card(
            "폰 행동명령",
            1,
            concat!(
                "아군 폰 하나에 행마권 1. 직전 적 턴에 두 ",
                "칸 전진한 폰이 인접하면 앙파상할 수 있습니다.",
            ),
            Common,
            grant_one_move,
        )
        .with_targets(|b| {
            allied_matching(b, |p| {
                b.piece_class(p.id) == PieceClass::Pawn || b.matches_kind(p, PAWN)
            })
        }),
        MinorOrder => card(
            "마이너 행동명령",
            2,
            "아군 마이너 하나에 행마권 1.",
            Common,
            grant_one_move,
        )
        .with_targets(|b| allied_matching(b, |p| b.piece_class(p.id) == PieceClass::Minor)),
        MajorOrder => card(
            "메이져 행동명령",
            3,
            "아군 메이져 기물 또는 킹 하나에 행마권 1.",
            Common,
            grant_one_move,
        )
        .with_targets(|b| {
            allied_matching(b, |p| {
                b.piece_class(p.id) == PieceClass::Major
                    || (!b.legacy_card_balance && b.matches_kind(p, KING))
            })
        }),
        Castling => {
            let mut definition = card(
                "캐슬링",
                2,
                concat!(
                    "경로가 빈 같은 행·열의 로얄을 메이져 쪽 2칸으로, ",
                    "메이져를 그 뒤 칸으로 이동. 즉시 턴 종료.",
                ),
                Common,
                |b, s, _| b.castle(target(s)?).map_err(engine_error),
            )
            .with_targets(|b| allied_matching(b, |p| b.castle_positions(p.id).is_some()));
            definition.ends_turn = true;
            definition.expedition_only =
                Some("지정된 아군 로얄이 있는 원정 전투에서만 사용할 수 있습니다.");
            definition
        }
        EnPassant => {
            let mut definition = card(
                "앙파상",
                1,
                "직전 적 턴에 두 칸 전진한 폰을 인접 폰으로 앙파상. 즉시 턴 종료.",
                Common,
                |b, s, _| b.en_passant(target(s)?).map_err(engine_error),
            )
            .with_targets(|b| allied_matching(b, |p| b.en_passant_action(p.id).is_some()));
            definition.ends_turn = true;
            definition
        }
        MindControl => card(
            "마인드 컨트롤",
            0,
            "적 기물 하나에 플레이어가 사용하는 행마권 1.",
            Common,
            grant_one_move,
        )
        .with_targets(|b| piece_targets(b, |p| p.owner == ENEMY)),
        Exile => card(
            "추방령",
            0,
            "양측의 폰과 마이너 기물 중 비로얄만 체력과 무관하게 제거.",
            Common,
            |b, _, _| {
                remove_matching(b, |class| {
                    matches!(class, PieceClass::Pawn | PieceClass::Minor)
                })
            },
        ),
        Revolution => card(
            "레볼루숑!",
            0,
            "양측의 비로얄 메이져 기물을 체력과 무관하게 제거.",
            Common,
            |b, _, _| remove_matching(b, |class| class == PieceClass::Major),
        ),
        RoyalRevolution => {
            let mut definition = card(
                "두 유 히여 더 피플 씽",
                0,
                concat!(
                    "선택한 아군을 이번 원정의 로얄로 지정합니다. ",
                    "이전 로얄은 원정 부대에서 영구 제거됩니다.",
                ),
                Common,
                |b, s, _| b.change_player_royal(target(s)?).map_err(engine_error),
            )
            .with_targets(nonroyal_allies);
            definition.expedition_only = Some("원정 부대의 로얄을 교체하는 카드입니다.");
            definition
        }
        Aerobics => card(
            "유산소 운동",
            1,
            "이번 전투 기물 하나의 체력 +1.",
            Common,
            |b, s, _| change_health(b, target(s)?, |hp| hp.saturating_add(1)),
        )
        .with_targets(combatants),
        Anaerobics => card(
            "무산소 운동",
            1,
            "이번 전투 기물 하나의 공격력 +1.",
            Common,
            |b, s, _| {
                let id = target(s)?;
                apply(
                    b,
                    EffectCommand::SetAttack {
                        target: id,
                        attack: b.stats(id).attack.saturating_add(1),
                    },
                )
            },
        )
        .with_targets(combatants),
        SwapStats => card(
            "오른손엔 방패 왼손엔 창",
            1,
            "기물 하나의 현재 체력과 공격력을 교환.",
            Common,
            swap_stats,
        )
        .with_targets(combatants),
        BadHand => card(
            "나쁜 손",
            0,
            "카드 2장 드로우 후 이번 턴 추가 드로우 금지.",
            Common,
            |_, _, ctx| {
                ctx.effects.extend([Draw(2), LockDraw]);
                Ok(())
            },
        ),
        PotOfGreed => card(
            "욕망의 단지",
            0,
            "카드 2장 드로우.",
            Rare,
            |_, _, ctx| {
                ctx.effects.push(Draw(2));
                Ok(())
            },
        ),
        Optimize => card(
            "최적화",
            1,
            "현재 손패 카드의 비용을 모두 1 감소.",
            Rare,
            |_, _, ctx| {
                ctx.effects.push(ReduceHandCosts(1));
                Ok(())
            },
        ),
        Overestimate => card(
            "과대평가",
            1,
            "이번 전투 아군 하나의 기물점수 2배.",
            Rare,
            |b, s, _| {
                let stats = b.stats_mut(target(s)?);
                stats.score_multiplier = stats.score_multiplier.saturating_mul(2);
                Ok(())
            },
        )
        .with_targets(allies),
        Steroids => card(
            "스테로이드",
            1,
            "이번 턴 기물 하나의 공격력 2배.",
            Rare,
            double_attack_this_turn,
        )
        .with_targets(combatants),
        FullArmor => card(
            "풀 플레이트 아머",
            2,
            concat!(
                "이번 전투 기물 하나의 체력 +3. 현재 체력을 ",
                "기준으로 최대 체력도 필요한 만큼 확장합니다.",
            ),
            Rare,
            |b, s, _| change_health(b, target(s)?, |hp| hp.saturating_add(3)),
        )
        .with_targets(combatants),
        AlekhineGun => card(
            "알레킨의 총",
            0,
            "룩-룩-퀸 진형의 맨 앞 룩을 선택. 전방 3개 파일의 양측 기물을 보드 끝까지 제거.",
            Rare,
            alekhine_gun,
        )
        .with_targets(gun_targets),
        MakeBaby => card(
            "아기 만들기",
            1,
            concat!(
                "룩-킹-퀸 앞에 폰 3개가 있으면 마지막 랭크 이외 빈칸에 ",
                "폰 하나를 생성합니다. 이 폰은 원정 부대에 합류합니다.",
            ),
            Rare,
            |b, s, _| {
                apply(
                    b,
                    EffectCommand::SummonPawn {
                        at: family_position(target(s)?),
                    },
                )
            },
        )
        .with_targets(|b| family_targets(b, false)),
        BloodOffering => {
            let mut definition = card(
                "피의 인신공양",
                0,
                "아군 비로얄 하나를 제거하고 기물점수만큼 마나 획득.",
                Epic,
                |b, s, ctx| {
                    ctx.effects.push(GainMana(sacrifice(b, target(s)?)?));
                    Ok(())
                },
            )
            .with_targets(nonroyal_allies);
            definition.legacy_cost = Some(2);
            definition
        }
        WealthOffering => card(
            "재물의 인신공양",
            2,
            "아군 비로얄 하나를 제거하고 기물점수만큼 드로우.",
            Epic,
            |b, s, ctx| {
                ctx.effects.push(Draw(sacrifice(b, target(s)?)? as usize));
                Ok(())
            },
        )
        .with_targets(nonroyal_allies),
        Bounty => {
            let mut definition = card(
                "포상금",
                2,
                "50골드 이상 필요. 원정 골드를 모두 지불하고 50골드당 아군 하나에 행마권 1.",
                Epic,
                bounty,
            )
            .with_targets(allies);
            definition.requirement = |_, resources| {
                if resources.gold.unwrap_or_default() >= 50 {
                    Ok(())
                } else {
                    Err("50골드 이상이 필요합니다.")
                }
            };
            definition.expedition_only = Some("원정 골드가 필요한 카드입니다.");
            definition
        }
        TacticalMove => card(
            "전술적 이동",
            0,
            "아군 하나에 이번 턴 비무장과 행마권 1.",
            Epic,
            tactical_move,
        )
        .with_targets(allies),
        Rename => {
            let mut definition = card(
                "인쟈부터 니 이름은 춘식이여",
                1,
                "이번 턴 아군 하나의 이름을 원하는 기물 이름으로 변경.",
                Epic,
                rename_piece,
            )
            .with_targets(allies);
            definition.requires_name = true;
            definition
        }
        AvengerLimiter => card(
            "리미터 해제",
            3,
            concat!(
                "기물 하나에 죽음의 문턱과 행마권 3. 다음 플레이어 턴 시작 시 사망. ",
                "전투가 먼저 끝나면 아군의 죽음의 문턱은 다음 전투로 이월됩니다.",
            ),
            Legendary,
            limiter,
        )
        .with_targets(combatants),
        Divinity => card(
            "신성",
            2,
            "이번 전투 동안 강화 가능한 모든 아군을 각자 무작위 경로로 한 단계 강화합니다.",
            Legendary,
            divinity,
        ),
        Scp500 => {
            let mut definition = card(
                "SCP-500",
                3,
                concat!(
                    "기물 하나의 모든 상태이상을 제거합니다. 다음 ",
                    "전투로 이월되는 상태이상도 해제합니다. 소멸.",
                ),
                Legendary,
                |b, s, _| apply(b, EffectCommand::ClearStatuses { target: target(s)? }),
            )
            .with_targets(combatants);
            definition.exhaust = true;
            definition
        }
        ClaudeOptimize => {
            let mut definition = card(
                "클로드 100불 플렌의 최적화",
                3,
                "현재 손패 카드의 비용을 모두 0으로. 소멸.",
                Legendary,
                |_, _, ctx| {
                    ctx.effects.push(SetHandCosts(0));
                    Ok(())
                },
            );
            definition.exhaust = true;
            definition
        }
        AllCharge => card(
            "전군 돌격",
            3,
            "모든 아군 기물에 행마권 1.",
            Legendary,
            |b, _, _| {
                for target in allies(b) {
                    apply(b, EffectCommand::GrantMoveRights { target, count: 1 })?;
                }
                Ok(())
            },
        ),
        DisarmAll => card(
            "갈!!!",
            0,
            "다음 적 턴 동안 모든 적 기물에 비무장.",
            Legendary,
            |b, _, _| {
                for target in piece_targets(b, |p| p.owner == ENEMY) {
                    apply(
                        b,
                        EffectCommand::ChangeStatus {
                            target,
                            change: StatusChange::Grant(StatusId::Disarmed, 1),
                        },
                    )?;
                }
                Ok(())
            },
        ),
        BabyRank => card(
            "얼마나 박아댄 거야",
            3,
            concat!(
                "아기 만들기 진형이면 마지막 랭크 이외의 빈 랭크를 ",
                "폰으로 채웁니다. 이 폰들은 원정 부대에 합류합니다.",
            ),
            Legendary,
            summon_pawn_rank,
        )
        .with_targets(|b| family_targets(b, true)),
        GunBarrage => card(
            "아-자-자-잣!!!",
            1,
            concat!(
                "룩-룩-퀸에 전투불능 3을 부여하고 맨 앞 룩 전방 5개 랭크의 모든 ",
                "기물의 체력을 2 줄입니다. 남은 전투불능은 같은 층의 다음 전투로 이월됩니다.",
            ),
            Legendary,
            gun_barrage,
        )
        .with_targets(gun_targets),
        SpiritBomb => card(
            "원기옥",
            3,
            "이번 전투 모든 아군에게 원기옥. 턴 종료 시 남은 행마권을 다음 턴으로 이월.",
            Legendary,
            |b, _, _| {
                for target in living_allies(b) {
                    apply(
                        b,
                        EffectCommand::ChangeStatus {
                            target,
                            change: StatusChange::Grant(StatusId::SpiritBomb, 1),
                        },
                    )?;
                }
                Ok(())
            },
        ),
        AllArmed => card(
            "전원 무장",
            3,
            "이번 전투 모든 아군의 공격력과 체력 +3.",
            Legendary,
            arm_allies,
        ),
        ComeHere => card(
            "일루와잇!",
            2,
            "킹 주변에 빈칸이 있으면 선택한 기물을 그중 무작위 한 칸으로 끌어옴.",
            Legendary,
            relocate_next_to_king,
        )
        .with_targets(come_here_targets),
        Interference => {
            let mut definition = card(
                "내정 간섭",
                4,
                "상대 로얄을 선택한 다른 적 기물로 변경.",
                Legendary,
                |b, s, _| b.change_enemy_royal(target(s)?).map_err(engine_error),
            )
            .with_targets(Battle::enemy_royal_candidates);
            definition.expedition_only =
                Some("지정된 상대 로얄이 있는 원정 전투에서만 사용할 수 있습니다.");
            definition
        }
        AbsoluteAuthority => card(
            "무소불위의 권력",
            2,
            "보드 위의 아무 기물 하나에 행마권 1.",
            Epic,
            grant_one_move,
        )
        .with_targets(|b| piece_targets(b, |_| true)),
        AuthoritarianOrder => card(
            "권위적 행동명령",
            1,
            "메이져·로얄을 제외한 아군 기물 하나에 행마권 1.",
            Rare,
            grant_one_move,
        )
        .with_targets(|b| {
            allied_matching(b, |p| {
                b.piece_class(p.id) != PieceClass::Major && !b.is_royal_piece(p.id)
            })
        }),
        SupplySupport => {
            let mut definition = card(
                "보급 지원",
                0,
                "원정 포탄량 +2. 남은 포탄은 다음 전투로 이월됩니다.",
                Common,
                |_, _, ctx| {
                    ctx.effects.push(GainAmmo(2));
                    Ok(())
                },
            );
            definition.requirement = |_, resources| {
                if resources.ammo.is_some() {
                    Ok(())
                } else {
                    Err("포탄 자원이 없습니다.")
                }
            };
            definition
        }
        Gambeson => card(
            "갬비슨",
            2,
            "기물 하나의 현재 체력을 2배로 늘립니다.",
            Rare,
            |b, s, _| change_health(b, target(s)?, |hp| hp.saturating_mul(2)),
        )
        .with_targets(combatants),
        Anarchist => {
            let mut definition = card(
                "아나키스트",
                0,
                "턴당 1회. 보드에 아군 폰이 없으면 아군 기물 하나에 행마권 1을 부여합니다.",
                Epic,
                grant_one_move,
            )
            .with_targets(allies);
            definition.once_per_turn = true;
            definition.requirement =
                |b, _| require_no_class(b, PieceClass::Pawn, "보드에 아군 폰이 없어야 합니다.");
            definition
        }
        Elitist => {
            let mut definition = card(
                "엘리트주의자",
                0,
                "턴당 1회. 보드에 아군 마이너 기물이 없으면 마나 3을 얻고 카드 3장을 뽑습니다.",
                Epic,
                |_, _, ctx| {
                    ctx.effects.extend([GainMana(3), Draw(3)]);
                    Ok(())
                },
            );
            definition.once_per_turn = true;
            definition.requirement = |b, _| {
                require_no_class(
                    b,
                    PieceClass::Minor,
                    "보드에 아군 마이너 기물이 없어야 합니다.",
                )
            };
            definition
        }
        NerveSeverance => card(
            "신경 절단",
            1,
            "기물 하나의 공격력을 0으로 만듭니다.",
            Epic,
            sever_nerves,
        )
        .with_targets(combatants),
        StandInHeaven => {
            let mut definition = card(
                "내가 하늘에 서겠다",
                0,
                concat!(
                    "보드에 아군 메이져 기물이 없으면 이번 턴 동안 ",
                    "모든 아군 비로얄 기물이 행마의 신처럼 움직입니다.",
                ),
                Legendary,
                |b, _, _| {
                    b.enable_movement_god_this_turn();
                    Ok(())
                },
            );
            definition.requirement = |b, _| {
                require_no_class(
                    b,
                    PieceClass::Major,
                    "보드에 아군 메이져 기물이 없어야 합니다.",
                )
            };
            definition
        }
        Adrenaline => card(
            "아드레날린",
            1,
            concat!(
                "기물 하나에 흥분을 부여합니다. 이번 전투 동안 ",
                "공격력이 늘어날 때마다 행마권 1을 얻습니다.",
            ),
            Legendary,
            |b, s, _| {
                apply(
                    b,
                    EffectCommand::ChangeStatus {
                        target: target(s)?,
                        change: StatusChange::Grant(StatusId::Excited, 1),
                    },
                )
            },
        )
        .with_targets(combatants),
    }
}

fn piece_targets(battle: &Battle, matches: impl Fn(Piece) -> bool) -> Vec<PieceId> {
    battle
        .board
        .base_cells()
        .iter()
        .flatten()
        .filter(|&&piece| matches(piece))
        .map(|piece| piece.id)
        .collect()
}

fn allied_matching(battle: &Battle, matches: impl Fn(Piece) -> bool) -> Vec<PieceId> {
    piece_targets(battle, |piece| piece.owner == PLAYER && matches(piece))
}

fn allies(battle: &Battle) -> Vec<PieceId> {
    allied_matching(battle, |_| true)
}

fn living_allies(battle: &Battle) -> Vec<PieceId> {
    allied_matching(battle, |piece| piece.kind != pieces::CORPSE)
}

fn nonroyal_allies(battle: &Battle) -> Vec<PieceId> {
    allied_matching(battle, |piece| !battle.is_royal_piece(piece.id))
}

fn combatants(battle: &Battle) -> Vec<PieceId> {
    piece_targets(battle, |piece| piece.owner <= ENEMY)
}

fn king_adjacent_empty(battle: &Battle) -> Option<Vec<Position>> {
    let (at, _) = battle
        .board
        .cells()
        .iter()
        .flatten()
        .filter(|piece| piece.owner == PLAYER && battle.matches_kind(**piece, KING))
        .find_map(|piece| battle.piece_position(piece.id))?;
    Some(
        (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| Position::new(at.file + dx, at.rank + dy)))
            .filter(|&at| {
                battle.board.contains_base(at) && battle.board.piece_at(at).ok().flatten().is_none()
            })
            .collect(),
    )
}

fn come_here_targets(battle: &Battle) -> Vec<PieceId> {
    if king_adjacent_empty(battle).is_some_and(|cells| !cells.is_empty()) {
        combatants(battle)
    } else {
        vec![]
    }
}

fn require_no_class(
    battle: &Battle,
    class: PieceClass,
    reason: &'static str,
) -> Result<(), &'static str> {
    if battle
        .board
        .cells()
        .iter()
        .flatten()
        .any(|p| p.owner == PLAYER && classification(p.kind).0 == class)
    {
        return Err(reason);
    }
    Ok(())
}

const FAMILY_TARGET_OFFSET: u32 = 10_000;

fn family_targets(battle: &Battle, whole_rank: bool) -> Vec<PieceId> {
    if battle.family_formations(PLAYER).is_empty() {
        return vec![];
    }
    (8..64)
        .filter(|&i| {
            battle.board.cells()[i].is_none()
                && (!whole_rank
                    || battle.board.cells()[i / 8 * 8..i / 8 * 8 + 8]
                        .iter()
                        .all(Option::is_none))
        })
        .map(|i| FAMILY_TARGET_OFFSET + i as u32)
        .collect()
}

fn family_position(id: PieceId) -> Position {
    let cell = (id - FAMILY_TARGET_OFFSET) as i32;
    Position::new(cell % 8, cell / 8)
}

fn gun_targets(battle: &Battle) -> Vec<PieceId> {
    battle
        .gun_formations(PLAYER)
        .into_iter()
        .map(|formation| formation[0])
        .collect()
}

fn target(selection: &CardSelection) -> Result<PieceId, String> {
    selection.target.ok_or_else(|| "대상을 선택하세요.".into())
}

fn apply(battle: &mut Battle, effect: EffectCommand<'_>) -> Result<(), String> {
    battle
        .execute_effect(effect)
        .map(|_| ())
        .map_err(engine_error)
}

fn grant_one_move(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    apply(
        battle,
        EffectCommand::GrantMoveRights {
            target: target(selection)?,
            count: 1,
        },
    )
}

fn tactical_move(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let target = target(selection)?;
    apply(battle, EffectCommand::GrantMoveRights { target, count: 1 })?;
    apply(
        battle,
        EffectCommand::ChangeStatus {
            target,
            change: StatusChange::Grant(StatusId::Disarmed, 1),
        },
    )
}

fn remove_matching(
    battle: &mut Battle,
    matches: impl Fn(PieceClass) -> bool,
) -> Result<(), String> {
    let targets = piece_targets(battle, |piece| {
        (battle.legacy_card_balance || !battle.is_royal_piece(piece.id))
            && matches(battle.piece_class(piece.id))
    });
    apply(battle, EffectCommand::ForceRemove { targets: &targets })
}

fn change_health(
    battle: &mut Battle,
    target: PieceId,
    health: impl FnOnce(i32) -> i32,
) -> Result<(), String> {
    let stats = battle.stats(target);
    apply(
        battle,
        EffectCommand::SetHealth {
            target,
            health: health(stats.health),
            max_health: stats.max_health,
        },
    )
}

fn swap_stats(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let target = target(selection)?;
    let stats = battle.stats(target);
    apply(
        battle,
        EffectCommand::SetAttack {
            target,
            attack: stats.health,
        },
    )?;
    apply(
        battle,
        EffectCommand::SetHealth {
            target,
            health: stats.attack,
            max_health: stats.max_health,
        },
    )
}

fn sever_nerves(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let target = target(selection)?;
    apply(battle, EffectCommand::SetAttack { target, attack: 0 })?;
    battle.stats_mut(target).temporary_attack = 0;
    Ok(())
}

fn double_attack_this_turn(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let target = target(selection)?;
    let previous = battle.stats(target).attack;
    let attack = previous.saturating_add(previous);
    apply(battle, EffectCommand::SetAttack { target, attack })?;
    let stats = battle.stats_mut(target);
    stats.temporary_attack = stats.temporary_attack.saturating_add(attack - previous);
    Ok(())
}

fn limiter(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let target = target(selection)?;
    apply(
        battle,
        EffectCommand::ChangeStatus {
            target,
            change: StatusChange::Grant(StatusId::DeathThreshold, 1),
        },
    )?;
    apply(battle, EffectCommand::GrantMoveRights { target, count: 3 })?;
    apply(
        battle,
        EffectCommand::ChangeStatus {
            target,
            change: StatusChange::Grant(StatusId::DiesNextTurn, 1),
        },
    )?;
    Ok(())
}

fn rename_piece(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let name = selection
        .name
        .as_ref()
        .filter(|name| pieces::ALL.iter().any(|piece| piece.name == *name))
        .ok_or_else(|| engine_error(crate::Error::IllegalAction))?;
    battle.stats_mut(target(selection)?).name = Some(name.clone());
    Ok(())
}

fn sacrifice(battle: &mut Battle, target: PieceId) -> Result<u32, String> {
    let score = battle.piece_score(target).max(0) as u32;
    apply(battle, EffectCommand::ForceRemove { targets: &[target] })?;
    Ok(score)
}

fn bounty(
    battle: &mut Battle,
    selection: &CardSelection,
    ctx: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let gold = ctx.resources.gold.ok_or("원정 골드가 필요한 카드입니다.")?;
    apply(
        battle,
        EffectCommand::GrantMoveRights {
            target: target(selection)?,
            count: gold / 50,
        },
    )?;
    ctx.effects.push(SpendGold(gold));
    Ok(())
}

fn divinity(
    battle: &mut Battle,
    _: &CardSelection,
    ctx: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let choices: Vec<_> = allies(battle)
        .into_iter()
        .filter_map(|id| {
            let mut options = battle.temporary_upgrade_options(id);
            options.retain(|&kind| {
                pieces::expansion_upgrade_allowed(kind, ctx.legacy_expansion_content)
            });
            (!options.is_empty()).then(|| (id, options[ctx.rng.index(options.len())]))
        })
        .collect();
    battle
        .apply_divinity_upgrades(&choices)
        .map_err(engine_error)
}

fn arm_allies(
    battle: &mut Battle,
    _: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    for target in living_allies(battle) {
        apply(
            battle,
            EffectCommand::SetAttack {
                target,
                attack: battle.stats(target).attack.saturating_add(3),
            },
        )?;
        // Only ordinary combat stats are modified. Boss health is stored separately.
        let stats = battle.stats_mut(target);
        stats.health = stats.health.saturating_add(3);
        stats.max_health = stats.max_health.saturating_add(3);
    }
    Ok(())
}

fn summon_pawn_rank(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let rank = family_position(target(selection)?).rank;
    for file in 0..8 {
        apply(
            battle,
            EffectCommand::SummonPawn {
                at: Position::new(file, rank),
            },
        )?;
    }
    Ok(())
}

fn remove_ahead_of_gun(
    battle: &mut Battle,
    front: PieceId,
    inside_area: impl Fn(Position, Position) -> bool,
) -> Result<(), String> {
    let (front, _) = battle
        .piece_position(front)
        .ok_or_else(|| engine_error(crate::Error::IllegalAction))?;
    let targets: Vec<_> = battle
        .board
        .base_cells()
        .iter()
        .enumerate()
        .filter_map(|(cell, piece)| {
            let at = Position::new(cell as i32 % 8, cell as i32 / 8);
            piece
                .filter(|_| at.rank < front.rank && inside_area(front, at))
                .map(|p| p.id)
        })
        .collect();
    apply(battle, EffectCommand::ForceRemove { targets: &targets })
}

fn alekhine_gun(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    remove_ahead_of_gun(battle, target(selection)?, |front, at| {
        (at.file - front.file).abs() <= 1
    })
}

fn gun_barrage(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let id = target(selection)?;
    let formation = battle
        .gun_formations(PLAYER)
        .into_iter()
        .find(|formation| formation[0] == id)
        .ok_or_else(|| engine_error(crate::Error::IllegalAction))?;
    if battle.legacy_gun_barrage {
        remove_ahead_of_gun(battle, id, |front, at| at.rank >= front.rank - 4)?;
    } else {
        let (front, _) = battle
            .piece_position(id)
            .ok_or_else(|| engine_error(crate::Error::IllegalAction))?;
        let files = battle.board.width() as i32;
        let cells: Vec<_> = ((front.rank - 5).max(0)..front.rank)
            .flat_map(|rank| (0..files).map(move |file| Position::new(file, rank)))
            .collect();
        apply(
            battle,
            EffectCommand::DamageArea {
                cells: &cells,
                damage: 2,
            },
        )?;
    }
    for target in formation {
        // Defeat reactions can remove members of the selected formation.
        battle
            .execute_effect_follow_up(EffectCommand::ChangeSelectedStatus {
                target,
                change: StatusChange::Grant(StatusId::Incapacitated, 3),
            })
            .map_err(engine_error)?;
    }
    Ok(())
}

fn relocate_next_to_king(
    battle: &mut Battle,
    selection: &CardSelection,
    _: &mut CardEffectContext<'_>,
) -> Result<(), String> {
    let empty = king_adjacent_empty(battle)
        .filter(|cells| !cells.is_empty())
        .ok_or_else(|| engine_error(crate::Error::IllegalAction))?;
    let to = empty[battle.random_battle_index(empty.len())];
    apply(
        battle,
        EffectCommand::Relocate {
            target: target(selection)?,
            to,
        },
    )
}
