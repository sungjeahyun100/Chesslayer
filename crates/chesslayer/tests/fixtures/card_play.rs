use chesslayer::{
    cards::{Card, CardKind},
    game::{Command, Game, RunPhase},
    Battle, PieceId,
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
    game.card_state_mut().unwrap().combat.mana = kind.definition().cost;
    game.card_state_mut().unwrap().combat.hand = vec![Card { id: 1, kind }];
    game.dispatch(Command::PlayCard { id: 1, target })?;
    *battle = game.battle;
    Ok(())
}
