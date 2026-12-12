use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingChoiceSave {
    pub prompt_id: String,
    pub targets: Vec<ChoiceTarget>,
    pub can_finish: bool,
    pub effect: ChoiceEffectSave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum ChoiceTarget {
    Piece(PieceId),
    Cell(Cell),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum ChoiceEffectSave {
    Status(StatusChangeSave),
    Ability {
        actor: PieceSave,
        source: PieceSave,
        ability: AbilityRef,
    },
    Formation,
    Relocate(PieceId),
    ReservePawn,
    Revenge(PieceId),
    LastDefense(PieceId),
    ExtraMove,
    ExtraMoveDestination(PieceId),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityRef {
    pub kind: PieceKey,
    pub layer: LayerId,
    pub id: AbilityKey,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum StatusChangeSave {
    Set(StatusKey, u8),
    Grant(StatusKey, u8),
    Reduce(StatusKey, u8),
    Clear(StatusKey),
}

use super::super::{ChoiceEffect, EffectChoice, PendingChoice, StatusChange};
use crate::AbilityTargeting;

#[derive(Clone, Copy)]
pub(in crate::battle) enum ChoicePrompt {
    Ability,
    MealAgility,
    Hunger,
    Formation,
    Relocate,
    ReservePawn,
    Revenge,
    LastDefense,
    ExtraMove,
    ExtraMoveDestination,
}

impl ChoicePrompt {
    fn id(self) -> &'static str {
        match self {
            Self::Ability => "ability",
            Self::MealAgility => "meal_agility",
            Self::Hunger => "hunger",
            Self::Formation => "formation",
            Self::Relocate => "relocate",
            Self::ReservePawn => "reserve_pawn",
            Self::Revenge => "revenge",
            Self::LastDefense => "last_defense",
            Self::ExtraMove => "extra_move",
            Self::ExtraMoveDestination => "extra_move_destination",
        }
    }

    pub(in crate::battle) fn text(self, effect: &ChoiceEffect) -> Option<&'static str> {
        Some(match (self, effect) {
            (Self::Ability, ChoiceEffect::Ability { ability, .. }) => match ability.target {
                AbilityTargeting::Ally { player_prompt }
                | AbilityTargeting::EnemyNonroyal { player_prompt, .. } => player_prompt,
                _ => return None,
            },
            (
                Self::MealAgility,
                ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Agility, _)),
            ) => crate::content::relics::GOLDEN_TRAY_PROMPT,
            (
                Self::Hunger,
                ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Hunger, _)),
            ) => "허기를 악화시킬 적 선택",
            (Self::Formation, ChoiceEffect::Formation) => {
                "전선잡기: 재배치할 기물 선택 (완료 가능)"
            }
            (Self::Relocate, ChoiceEffect::Relocate(_)) => "전선잡기: 이동할 빈 칸 선택",
            (Self::ReservePawn, ChoiceEffect::ReservePawn) => "교대 병력: 예비 폰을 배치할 칸 선택",
            (Self::Revenge, ChoiceEffect::Revenge(_)) => "전우의 복수: 반격할 아군 선택",
            (Self::LastDefense, ChoiceEffect::LastDefense(_)) => "최후의 방어선: 반격할 사수 선택",
            (Self::ExtraMove, ChoiceEffect::ExtraMove) => "인해전술: 추가 이동할 아군 선택",
            (Self::ExtraMoveDestination, ChoiceEffect::ExtraMoveDestination(_)) => {
                "인해전술: 이동할 칸 선택"
            }
            _ => return None,
        })
    }

    fn for_effect(effect: &ChoiceEffect) -> Option<Self> {
        Some(match effect {
            ChoiceEffect::Ability { .. } => Self::Ability,
            ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Agility, _)) => {
                Self::MealAgility
            }
            ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Hunger, _)) => Self::Hunger,
            ChoiceEffect::Status(_) => return None,
            ChoiceEffect::Formation => Self::Formation,
            ChoiceEffect::Relocate(_) => Self::Relocate,
            ChoiceEffect::ReservePawn => Self::ReservePawn,
            ChoiceEffect::Revenge(_) => Self::Revenge,
            ChoiceEffect::LastDefense(_) => Self::LastDefense,
            ChoiceEffect::ExtraMove => Self::ExtraMove,
            ChoiceEffect::ExtraMoveDestination(_) => Self::ExtraMoveDestination,
        })
    }
}

impl ChoiceEffect {
    fn uses_cells(&self) -> bool {
        matches!(
            self,
            Self::Relocate(_) | Self::ReservePawn | Self::ExtraMoveDestination(_)
        )
    }

    fn export_state(&self) -> ChoiceEffectSave {
        match *self {
            Self::Status(change) => ChoiceEffectSave::Status(change.export_state()),
            Self::Ability {
                actor,
                source,
                source_layer,
                ability,
            } => ChoiceEffectSave::Ability {
                actor: actor.into(),
                source: source.into(),
                ability: AbilityRef {
                    kind: piece_key(source.kind),
                    layer: source_layer,
                    id: ability.id.0.into(),
                },
            },
            Self::Formation => ChoiceEffectSave::Formation,
            Self::Relocate(id) => ChoiceEffectSave::Relocate(id),
            Self::ReservePawn => ChoiceEffectSave::ReservePawn,
            Self::Revenge(id) => ChoiceEffectSave::Revenge(id),
            Self::LastDefense(id) => ChoiceEffectSave::LastDefense(id),
            Self::ExtraMove => ChoiceEffectSave::ExtraMove,
            Self::ExtraMoveDestination(id) => ChoiceEffectSave::ExtraMoveDestination(id),
        }
    }

    fn restore_state(state: ChoiceEffectSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        Ok(match state {
            ChoiceEffectSave::Status(change) => {
                Self::Status(StatusChange::restore_state(change, ctx)?)
            }
            ChoiceEffectSave::Ability {
                actor,
                source,
                ability,
            } => {
                let actor = actor.restore_state(&ctx.field("actor"))?;
                let source = source.restore_state(&ctx.field("source"))?;
                let ctx = ctx.field("ability");
                let definition = ctx.field("kind").definition(&ability.kind)?;
                if source.kind != definition.kind || !definition.has_layer(ability.layer) {
                    return Err(
                        ctx.invalid("ability source kind or layer disagrees with its definition")
                    );
                }
                let registered = ctx.unique(
                    definition
                        .abilities_on_layer(ability.layer)
                        .iter()
                        .filter(|a| a.id.0 == ability.id.0),
                    &ability.id.0,
                    "piece_abilities",
                )?;
                Self::Ability {
                    actor,
                    source,
                    source_layer: ability.layer,
                    ability: registered,
                }
            }
            ChoiceEffectSave::Formation => Self::Formation,
            ChoiceEffectSave::Relocate(id) => Self::Relocate(id),
            ChoiceEffectSave::ReservePawn => Self::ReservePawn,
            ChoiceEffectSave::Revenge(id) => Self::Revenge(id),
            ChoiceEffectSave::LastDefense(id) => Self::LastDefense(id),
            ChoiceEffectSave::ExtraMove => Self::ExtraMove,
            ChoiceEffectSave::ExtraMoveDestination(id) => Self::ExtraMoveDestination(id),
        })
    }
}

impl PendingChoice {
    pub(in crate::battle::mechanics) fn export_state(&self) -> PendingChoiceSave {
        PendingChoiceSave {
            prompt_id: self.prompt.id().into(),
            targets: self
                .view
                .targets
                .iter()
                .map(|&id| {
                    if self.effect.uses_cells() {
                        ChoiceTarget::Cell((id - 10000) as u8)
                    } else {
                        ChoiceTarget::Piece(id)
                    }
                })
                .collect(),
            can_finish: self.view.can_finish,
            effect: self.effect.export_state(),
        }
    }

    pub(in crate::battle::mechanics) fn restore_state(
        state: PendingChoiceSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let effect = ChoiceEffect::restore_state(state.effect, &ctx.field("effect"))?;
        let prompt = ChoicePrompt::for_effect(&effect)
            .filter(|prompt| prompt.id() == state.prompt_id)
            .ok_or_else(|| {
                ctx.field("prompt_id")
                    .missing("choice_prompts", &state.prompt_id)
            })?;
        let name = prompt
            .text(&effect)
            .ok_or_else(|| ctx.field("prompt_id").invalid("invalid choice prompt"))?;
        if state.targets.is_empty() {
            return Err(ctx.field("targets").invalid("empty pending choice"));
        }
        let targets = state
            .targets
            .into_iter()
            .enumerate()
            .map(|(index, target)| {
                let ctx = ctx.field("targets").index(index);
                match target {
                    ChoiceTarget::Cell(cell) if effect.uses_cells() => {
                        ctx.position(cell, 100)?;
                        Ok(10000 + u32::from(cell))
                    }
                    ChoiceTarget::Piece(id) if !effect.uses_cells() => Ok(id),
                    _ => Err(ctx.invalid("choice target has the wrong tag")),
                }
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            prompt,
            view: EffectChoice {
                name: name.into(),
                targets,
                can_finish: state.can_finish,
            },
            effect,
        })
    }
}

impl StatusChange {
    fn export_state(self) -> StatusChangeSave {
        let key = |id| StatusKey(enum_key(id));
        match self {
            Self::Set(id, n) => StatusChangeSave::Set(key(id), n),
            Self::Grant(id, n) => StatusChangeSave::Grant(key(id), n),
            Self::Reduce(id, n) => StatusChangeSave::Reduce(key(id), n),
            Self::Clear(id) => StatusChangeSave::Clear(key(id)),
        }
    }

    fn restore_state(state: StatusChangeSave, ctx: &RestoreContext) -> Result<Self, SaveError> {
        Ok(match state {
            StatusChangeSave::Set(id, n) => Self::Set(ctx.status(&id)?, n),
            StatusChangeSave::Grant(id, n) => Self::Grant(ctx.status(&id)?, n),
            StatusChangeSave::Reduce(id, n) => Self::Reduce(ctx.status(&id)?, n),
            StatusChangeSave::Clear(id) => Self::Clear(ctx.status(&id)?),
        })
    }
}
