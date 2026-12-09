use super::*;
use crate::modes::{avenger::DEFINITION, ModeInfo, RewardRules, RouteRules, ShopRules, UpgradeEdge};
use content::pieces::{BISHOP, RIFLEMAN, SNIPER};

fn custom_reward(kind: &'static str) -> Reward {
    Reward::Custom(CustomReward {
        kind,
        name: "테스트 보상",
        description: "",
        image: None,
        data: serde_json::Value::Null,
    })
}

static GATED: ModeDefinition = ModeDefinition {
    character: ModeInfo {
        id: "reward_gate_test",
        ..DEFINITION.character
    },
    save_revision: None,
    starting_roster: DEFINITION.starting_roster,
    encounters: DEFINITION.encounters,
    campaign_encounter_visible: DEFINITION.campaign_encounter_visible,
    legacy_setup_encounter: DEFINITION.legacy_setup_encounter,
    archived_simulator_encounter: DEFINITION.archived_simulator_encounter,
    deploy: DEFINITION.deploy,
    tech_tree: &[
        UpgradeEdge { from: BISHOP, to: RIFLEMAN, key: "rifleman", effect: "", requirement: "", required_owned: &[] },
        UpgradeEdge { from: RIFLEMAN, to: SNIPER, key: "sniper", effect: "", requirement: "", required_owned: &[] },
    ],
    rest_upgrades: true,
    combat_only_upgrades: &[],
    battle_rules: DEFINITION.battle_rules,
    configure_battle: DEFINITION.configure_battle,
    on_battle_finished: Some(|game| {
        if let Some(record) = game.capture_records().last() {
            assert_eq!(record.victim_id, game.battle.royal_id);
            assert!(game.battle.player_pieces().iter().any(|piece| piece.moved));
            game.gold += 1;
        }
    }),
    starting_mode_state: None,
    snapshot_view: None,
    cards: None,
    nodes: crate::game::NodeDefinitions::WITHOUT_EVENTS,
    shop: ShopRules::NONE,
    items: &[],
    ammo_capacity: None,
    rewards: RewardRules {
        relics: |_| &[],
        victory_gold: |_, _| 0,
        offers: |_| {
            vec![
                custom_reward("reject"),
                Reward::Relic(Relic::Haste),
                custom_reward("gold"),
            ]
        },
        can_claim: |_, _| true,
        claim: |game, offer| match &offer.reward {
            Reward::Relic(relic) => {
                game.grant_relic(*relic);
                Ok(())
            }
            Reward::Custom(reward) => {
                game.gold += game.rng.index(50) as u32 + 1;
                game.log("보상 적용");
                if reward.kind == "reject" {
                    return Err("실패 시 상태 복원 검증".into());
                }
                Ok(())
            }
            Reward::Card(_) => Err("카드가 없습니다.".into()),
        },
        can_claim_upgrade: |game| game.reward_upgrades_claimed() < 2,
        claim_upgrade: |game, id, target| game.upgrade_piece(id, target, "보상"),
        can_continue: |game| game.reward_offers_claimed() == 2 && game.gold > 0,
    },
    route: RouteRules {
        campaign: DEFINITION.route.campaign,
        last_floor: DEFINITION.route.last_floor,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: None,
    },
    dispatch: None,
};

#[test]
fn mode_receives_the_final_capture_before_survivors_return_to_origin() {
    let mut game = Game::from_definition(&GATED, 7, GATED.current_campaign_route()).unwrap();
    game.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
    let from = game.battle.player_pieces().iter().find_map(|piece| piece.position).unwrap();
    let to = game.battle.board.cells().iter().position(Option::is_none).unwrap();
    let to = game.battle.board.position(to).unwrap();
    let step = crate::ActionStep::new(from, to, to, crate::Effect::Move);
    game.battle.apply_resolved_card_effect(&crate::DefaultAction::one(step)).unwrap();
    let royal = game.battle.royal_id;
    let gold = game.gold;
    game.battle.force_remove(&[royal]).unwrap();
    game.check_finish().unwrap();
    assert_eq!(game.phase, RunPhase::Reward);
    assert_eq!(game.gold, gold + 1);
    assert_eq!(game.capture_records().last().unwrap().victim_id, royal);
    assert!(game.battle.player_pieces().iter().all(|piece| !piece.moved));
    game.check_finish().unwrap();
    assert_eq!(game.gold, gold + 1);
}

#[test]
fn mode_can_disable_an_existing_upgrade_path() {
    use content::pieces::{PAWN, TEMPEST_PAWN};

    let mut game = Game::from_definition(&GATED, 7, GATED.current_campaign_route()).unwrap();
    game.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    let pawn = game.battle.player_pieces().iter().find(|p| p.kind == PAWN).unwrap().id;
    assert!(DEFINITION.upgrades().permanent_from(PAWN).any(|edge| edge.to == TEMPEST_PAWN));
    assert!(game.dispatch(Command::ClaimUpgrade { id: pawn, target: TEMPEST_PAWN }).is_err());
    assert!(game.developer_set_upgrade(pawn, TEMPEST_PAWN).is_err());
    let snapshot = game.snapshot();
    assert!(snapshot.upgrade_paths.iter().all(|upgrade| upgrade.from != PAWN));
    let option = snapshot.rest_options.iter().find(|option| option.id == pawn).unwrap();
    assert!(!option.can_upgrade);
    assert_eq!(game.reward_upgrades_claimed(), 0);
}

#[test]
fn reward_claims_and_legacy_continuation_use_the_active_mode_policy() {
    let mut game = Game::from_definition(&GATED, 7, GATED.current_campaign_route()).unwrap();
    let win = |game: &mut Game| {
        game.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
        game.debug_finish_battle(PLAYER).unwrap();
    };
    win(&mut game);
    let node = game.current_node.unwrap();
    let initial = game.snapshot();
    assert!(!initial.can_continue_reward);
    assert!(initial.can_claim_upgrade);
    assert_eq!(initial.rewards.len(), 1);
    let failed = initial.reward_offers[0].id;
    let relic = initial.reward_offers[1].id;
    let gold = initial.reward_offers[2].id;

    assert!(game.dispatch(Command::ContinueReward).is_err());
    assert!(game.dispatch(Command::AdvanceFloor).is_err());
    assert!(game.dispatch(Command::ChooseReward { index: 0 }).is_err());
    assert!(!game.relics.contains(&Relic::Haste));
    assert_eq!(game.reward_offers_claimed(), 0);
    assert_eq!(game.phase, RunPhase::Reward);

    game.dispatch(Command::ClaimReward { index: 0 }).unwrap();
    assert!(game.relics.contains(&Relic::Haste));
    assert!(!game.snapshot().reward_offers[1].can_claim);
    assert!(game
        .dispatch(Command::ClaimRewardOffer { id: relic })
        .is_err());
    assert!(game.dispatch(Command::ClaimReward { index: 1 }).is_err());
    assert!(game.dispatch(Command::ContinueReward).is_err());

    let bishop = game
        .battle
        .player_pieces()
        .iter()
        .find(|p| p.kind == BISHOP)
        .unwrap()
        .id;
    for target in [RIFLEMAN, SNIPER] {
        game.dispatch(Command::ClaimUpgrade { id: bishop, target })
            .unwrap();
    }
    assert_eq!(game.reward_upgrades_claimed(), 2);
    assert!(!game.snapshot().can_claim_upgrade);
    assert!(game
        .dispatch(Command::ClaimUpgrade {
            id: bishop,
            target: BISHOP
        })
        .is_err());
    assert!(game.dispatch(Command::ContinueReward).is_err());

    let before = serde_json::to_value(game.snapshot()).unwrap();
    let mut unchanged_rng = game.rng.clone();
    assert!(game
        .dispatch(Command::ClaimRewardOffer { id: failed })
        .is_err());
    assert_eq!(serde_json::to_value(game.snapshot()).unwrap(), before);
    assert_eq!(
        game.rng.clone().index(usize::MAX),
        unchanged_rng.index(usize::MAX)
    );

    game.dispatch(Command::ClaimRewardOffer { id: gold })
        .unwrap();
    assert!(game.snapshot().can_continue_reward);
    game.dispatch(Command::ContinueReward).unwrap();
    // A map effect may spend the resource that enabled the initial exit.
    game.gold = 0;
    game.dispatch(Command::SelectNode { id: node }).unwrap();
    let reopened = game.snapshot();
    assert!(reopened.can_continue_reward);
    assert_eq!(
        reopened
            .reward_offers
            .iter()
            .map(|offer| (offer.id, offer.claimed))
            .collect::<Vec<_>>(),
        [(failed, false), (relic, true), (gold, true)]
    );
    assert_eq!(reopened.reward_upgrades_claimed, 2);
    game.dispatch(Command::ContinueReward).unwrap();
    win(&mut game);
    assert!(game
        .dispatch(Command::ClaimRewardOffer { id: gold })
        .is_err());
    assert_eq!(game.reward_offers_claimed(), 0);
    assert_eq!(game.reward_upgrades_claimed(), 0);
}
