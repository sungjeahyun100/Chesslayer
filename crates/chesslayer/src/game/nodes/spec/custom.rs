use super::*;

#[derive(Serialize, Deserialize)]
#[serde(remote = "Position", deny_unknown_fields)]
struct Coordinate {
    file: i32,
    rank: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugEnemyPiece {
    pub id: PieceId,
    pub kind: PieceType,
    #[serde(with = "Coordinate")]
    pub position: Position,
    pub hp: Option<i32>,
    pub max_health: Option<i32>,
    pub attack: Option<i32>,
    #[serde(default)]
    pub neutral: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugCellEffect {
    #[serde(with = "Coordinate")]
    pub cell: Position,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomEncounterSpec {
    pub enemies: Vec<DebugEnemyPiece>,
    pub royal_id: PieceId,
    #[serde(default)]
    pub additional_royal_ids: Vec<PieceId>,
    #[serde(default)]
    pub cell_effects: Vec<DebugCellEffect>,
    #[serde(default)]
    pub enemy_statuses: Vec<DebugStatus>,
    pub mana: Option<u32>,
}

impl CustomEncounterSpec {
    pub(in crate::game) fn validate(&self) -> Result<(), String> {
        let inside = |p: Position| (0..8).contains(&p.file) && (0..8).contains(&p.rank);
        let mut ids = HashSet::new();
        let mut cells = HashSet::new();
        for p in &self.enemies {
            if p.id == 0
                || p.id == PieceId::MAX
                || !ids.insert(p.id)
                || !inside(p.position)
                || !cells.insert(p.position)
                || pieces::definition(p.kind).is_none()
                || p.hp.is_some_and(|hp| hp < 1)
                || p.max_health.is_some_and(|max| max < p.hp.unwrap_or(1))
                || p.attack.is_some_and(|attack| attack < 0)
            {
                return Err(format!("잘못된 커스텀 전투 기물: {}", p.id));
            }
        }
        let mut royals = HashSet::new();
        for &id in self.additional_royal_ids.iter().chain([&self.royal_id]) {
            if !royals.insert(id)
                || !self
                    .enemies
                    .iter()
                    .any(|p| p.id == id && !p.neutral && p.kind != pieces::CORPSE)
            {
                return Err("적 로얄 기물 지정이 잘못되었습니다.".into());
            }
        }
        if self.enemy_statuses.iter().any(|s| !ids.contains(&s.id)) {
            return Err("개막 상태 대상이 없습니다.".into());
        }
        for effect in &self.cell_effects {
            if !inside(effect.cell)
                || content::cell_effects::definition_for_key(&effect.id).is_none()
            {
                return Err("칸 효과 또는 위치가 잘못되었습니다.".into());
            }
        }
        Ok(())
    }

    pub(in crate::game) fn encounter(&self, players: &[PlayerPiece]) -> Result<Encounter, String> {
        if self.enemies.iter().any(|e| {
            players
                .iter()
                .any(|p| p.id == e.id || p.position == Some(e.position))
        }) {
            return Err("아군과 커스텀 기물의 위치 또는 ID가 겹칩니다.".into());
        }
        Ok(Encounter {
            royal_id: self.royal_id,
            additional_royal_ids: self.additional_royal_ids.clone(),
            enemies: self
                .enemies
                .iter()
                .map(|p| EnemyPiece {
                    id: p.id,
                    kind: p.kind,
                    position: p.position,
                    stats_override: None,
                })
                .collect(),
        })
    }

    pub(in crate::game) fn apply(&self, battle: &mut Battle) -> Result<(), String> {
        for p in &self.enemies {
            if battle.piece_position(p.id).is_none() {
                continue;
            }
            if p.hp.is_some() || p.max_health.is_some() {
                let stats = battle.stats(p.id);
                let max = p
                    .max_health
                    .unwrap_or(stats.max_health.max(p.hp.unwrap_or(1)));
                battle.set_health(p.id, p.hp.unwrap_or(stats.health.min(max)), max);
            }
            if let Some(attack) = p.attack {
                battle.set_attack(p.id, attack);
            }
        }
        for s in &self.enemy_statuses {
            if battle.piece_position(s.id).is_some() {
                let count = if s.ignore_cap {
                    s.stacks
                } else {
                    s.status.definition().stacking.normalize(s.stacks)
                };
                battle
                    .execute_effect_follow_up(EffectCommand::ChangeStatus {
                        target: s.id,
                        change: StatusChange::Set(s.status, count),
                    })
                    .map_err(engine_error)?;
            }
        }
        for effect in &self.cell_effects {
            let definition = content::cell_effects::definition_for_key(&effect.id)
                .ok_or("알 수 없는 칸 효과입니다.")?;
            battle
                .execute_effect(EffectCommand::ApplyCellEffect {
                    at: effect.cell,
                    id: definition.id,
                    source: CellEffectSource {
                        owner: ENEMY,
                        piece_id: None,
                    },
                })
                .map_err(engine_error)?;
        }
        if let Some(mana) = self.mana {
            battle.set_mana(mana).map_err(engine_error)?;
        }
        Ok(())
    }
}
