use super::{finish, random_participant, HeroService};
use crate::content::{encounters::FIRST_ENCOUNTER_PIECE_ID, pieces::ROOK};
use crate::game::{EventPiece, EventStage, EventView, Game};
use crate::save::{DuelFinish, RestoreContext, SaveError};
use crate::{battle_cell, battle_position, EnemyPiece, PieceId, PieceType, Position};

// Provisional encounter, independent of campaign encounter pools.
const ENEMY_KIND: PieceType = ROOK;
const PLAYER_START: Position = Position::new(4, 6);
const ENEMY_START: Position = Position::new(3, 0);

pub(super) fn prepare(game: &mut Game) -> Result<HeroService, String> {
    Ok(HeroService::Duel {
        participant: random_participant(game)?,
        start_cell: battle_cell(PLAYER_START),
        enemy: EventPiece {
            id: FIRST_ENCOUNTER_PIECE_ID,
            definition: ENEMY_KIND.into(),
            cell: Some(battle_cell(ENEMY_START)),
        },
        won: None,
    })
}

pub(super) fn start(
    game: &mut Game,
    id: PieceId,
    enemy: EventPiece,
    cell: usize,
) -> Result<(), String> {
    let mut participant = game
        .battle
        .outcome()
        .into_iter()
        .find(|piece| piece.id == id && piece.position.is_some() && !game.battle.is_royal_piece(id))
        .ok_or("유효한 앰부쉬 참가자가 없습니다.")?;
    participant.position = battle_position(cell);
    participant.moved = false;
    let event = game.active_event_mut();
    event.choices.clear();
    let instance_id = event.instance_id;
    game.start_event_duel(
        participant,
        EnemyPiece {
            id: enemy.id,
            kind: enemy.definition.kind,
            position: enemy
                .cell
                .and_then(battle_position)
                .ok_or("앰부쉬 적 위치가 올바르지 않습니다.")?,
        },
        instance_id,
    )
}

pub(crate) fn resolve(game: &mut Game, victory: bool) -> Result<(), String> {
    let Some(HeroService::Duel {
        participant, won, ..
    }) = game
        .active_event_mut()
        .hero
        .as_mut()
        .map(|hero| &mut hero.service)
    else {
        return Err("앰부쉬 전투 정보가 없습니다.".into());
    };
    let id = participant.id;
    *won = Some(victory);
    if victory {
        finish(game, None, "기습을 물리쳤습니다.", vec![]);
    } else {
        let loss = game.lose_event_piece(id)?;
        finish(
            game,
            None,
            "기습을 당한 아군 기물이 사망했습니다.",
            vec![loss],
        );
    }
    Ok(())
}

pub(super) fn restore(
    finish: DuelFinish,
    visit: Option<&EventView>,
    ctx: &RestoreContext,
) -> Result<u32, SaveError> {
    let DuelFinish::HeroAmbush { instance_id } = finish;
    if !visit.is_some_and(|visit| {
        visit.instance_id == instance_id
            && visit.stage == EventStage::Choosing
            && matches!(
                visit.hero.as_ref().map(|hero| &hero.service),
                Some(HeroService::Duel { won: None, .. })
            )
    }) {
        return Err(ctx.reference(instance_id));
    }
    Ok(instance_id)
}
