use chesslayer::{
    cards::{Card, CardKind},
    content::BASE_MANA,
    game::{Command, Game, RunPhase},
    Battle, ManaPolicy, ManaRecovery, PieceId,
};

pub fn play_on_board(
    battle: &mut Battle,
    kind: CardKind,
    target: Option<PieceId>,
) -> Result<(), String> {
    let mut game = Game::new("avenger", 41)?;
    game.simulator = true;
    game.phase = RunPhase::Combat;
    game.battle = battle.clone();
    game.battle.configure_mana(ManaPolicy {
        initial: kind.definition().cost,
        turn_start: ManaRecovery::Reset(BASE_MANA),
    });
    game.card_state_mut().unwrap().combat.hand = vec![Card { id: 1, kind }];
    game.dispatch(Command::PlayCard { id: 1, target })?;
    *battle = game.battle;
    Ok(())
}
