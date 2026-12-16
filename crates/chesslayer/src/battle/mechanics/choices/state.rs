use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingChoiceSave {
    pub prompt_id: String,
    pub targets: Vec<PieceId>,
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
pub enum ChoiceEffectSave {
    Status(StatusChangeSave),
    Ability {
        actor: PieceSave,
        source: PieceSave,
        ability: AbilityRef,
    },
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
    Hunger,
}

impl ChoicePrompt {
    fn id(self) -> &'static str {
        match self {
            Self::Ability => "ability",
            Self::Hunger => "hunger",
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
                Self::Hunger,
                ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Hunger, _)),
            ) => "허기를 악화시킬 적 선택",
            _ => return None,
        })
    }

    fn for_effect(effect: &ChoiceEffect) -> Option<Self> {
        Some(match effect {
            ChoiceEffect::Ability { .. } => Self::Ability,
            ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Hunger, _)) => Self::Hunger,
            ChoiceEffect::Status(_) => return None,
        })
    }
}

impl ChoiceEffect {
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
        })
    }
}

impl PendingChoice {
    pub(in crate::battle::mechanics) fn export_state(&self) -> PendingChoiceSave {
        PendingChoiceSave {
            prompt_id: self.prompt.id().into(),
            targets: self.view.targets.clone(),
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
        Ok(Self {
            prompt,
            view: EffectChoice {
                name: name.into(),
                targets: state.targets,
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
