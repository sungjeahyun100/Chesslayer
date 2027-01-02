//! Cells follow tests/special_abilities.rs: the featured side advances from 0 toward 63.
use super::*;
use content::pieces as p;

pub struct PlaytestPresetEntry {
    pub id: &'static str,
    pub category: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub covered_pieces: &'static [PieceType],
    pub checklist: &'static [&'static str],
    pub supports_mirror: bool,
    boss: bool,
    cells: &'static [usize],
    allies: &'static [(PieceType, usize)],
    opponents: &'static [(PieceType, usize)],
    relics: &'static [Relic],
}

const PATH: &str = "기본·변형 행마";
const GOAL: &str = "특수 승리·교환·흡수";
const FEAST: &str = "연회·시체·역병";
const SHOT: &str = "사격·폭발·은신";
const BOSS: &str = "보스·모노피스";
const RULE: &str = "유물·규칙 교차";

macro_rules! board {
    (@boss BOSS) => { true };
    (@boss $category:ident) => { false };
    (@mirror RULE) => { false };
    (@mirror $category:ident) => { true };
    ($id:literal, $category:ident, $title:literal, $summary:literal,
     [$($check:literal),+], [$($kind:ident:$cell:literal),+],
     [$($ally:ident:$a:literal),*], [$($enemy:ident:$e:literal),*] $(, [$($relic:ident),*])?) => {
        PlaytestPresetEntry {
            id: $id, boss: board!(@boss $category), category: $category, title: $title, summary: $summary,
            covered_pieces: &[$(p::$kind),+], cells: &[$($cell),+],
            checklist: &[$($check),+], supports_mirror: board!(@mirror $category),
            allies: &[$((p::$ally,$a)),*], opponents: &[$((p::$enemy,$e)),*],
            relics: &[$($(Relic::$relic),*)?],
        }
    };
}

#[rustfmt::skip]
pub static PLAYTEST_PRESETS: &[PlaytestPresetEntry] = &[
    board!("pt-base-chess", PATH, "기본 체스", "폰의 전진과 여섯 기물의 포획 범위를 비교합니다.",
        ["폰의 대각선 포획", "나이트의 뛰어넘기와 장거리 기물의 차단"],
        [PAWN:11, KNIGHT:17, BISHOP:20, ROOK:22, QUEEN:25, KING:7], [], [PAWN:18,ROOK:38]),
    board!("pt-multi-step-kings", PATH, "연속 행마와 왕", "같은 진형에서 도약과 다단 이동을 비교합니다.",
        ["아마존의 직선과 도약", "두 번과 세 번 꺾을 때의 도착 칸"],
        [AMAZON:16, ROYAL_KNIGHT:18, DOUBLE_KING:20, TRIPLE_KING:22, LOBSTER:27], [], [PAWN:36,ROOK:46]),
    board!("pt-tempest-suite", PATH, "폭풍 기물", "기본형에서 늘어난 이동 범위를 살핍니다.",
        ["폰과 나이트의 전진 후보", "장거리 기물 앞의 적 포획"],
        [TEMPEST_PAWN:16, TEMPEST_KNIGHT:18, TEMPEST_BISHOP:20, TEMPEST_ROOK:22, TEMPEST_QUEEN:27], [], [PAWN:25,ROOK:38]),
    board!("pt-typhoon-suite", PATH, "태풍 기물", "모서리와 중앙에서 변형 행마를 비교합니다.",
        ["가장자리의 도약 범위", "첫 장애물 너머의 후보"],
        [TYPHOON_KNIGHT:16, TYPHOON_BISHOP:19, TYPHOON_ROOK:22, TYPHOON_QUEEN:28], [], [PAWN:38,ROOK:43]),
    board!("pt-bouncing-walls", PATH, "반사와 탄성체", "반사 기물 앞에 탄성체를 둔 진형입니다.",
        ["반사 룩과 탄성체의 경로", "벽에 닿은 대각선의 도착 칸"],
        [BOUNCING_PAWN:16, ELASTIC_BODY:36, BOUNCING_ROOK:28, BOUNCING_BISHOP:23, BOUNCING_QUEEN:25, BOUNCING_KNIGHTRIDER:10, CARDINAL:12, CULT_LEADER:14], [], [PAWN:42,ROOK:45]),
    board!("pt-advanced-paths", PATH, "꺾기와 복합 경로", "긴 경로와 방향 전환을 한 판에서 비교합니다.",
        ["훅의 직각 전환", "나이트라이더의 연속 도약"],
        [HOOK:16, KNIGHTRIDER:10, UNICORN:20, TENGU:14, MOVEMENT_GOD:27, BOUNCING_TEMPEST_ROOK:24, BOUNCING_TEMPEST_BISHOP:22, BOUNCING_TEMPEST_QUEEN:29], [], [PAWN:40,ROOK:43]),
    board!("pt-infantry-vanguard", PATH, "보병과 선봉 지휘관", "무기별 사거리와 지휘관의 연속 행동을 확인합니다.",
        ["보병 네 종류의 포획 범위", "지휘관의 첫 행동 후 남은 행동"],
        [AXE_INFANTRY:16, SPEAR_INFANTRY:18, SWORD_INFANTRY:20, HALBERD_INFANTRY:22, VANGUARD_OFFICER:9, MOUNTED_OFFICER:13, VANGUARD_COMMANDER:25, MOUNTED_COMMANDER:29], [], [PAWN:33,PAWN:37,ROOK:44]),
    board!("pt-movement-goals", GOAL, "결승선과 언덕", "한 걸음 앞에 끝줄과 중앙 목표 칸을 둡니다.",
        ["경주 왕과 기수의 끝줄 진입", "언덕 왕의 중앙 진입 즉시 승리"],
        [RACING_KING:50, JOCKEY:53, HILL_KING:19], [], []),
    board!("pt-gambler-dice", GOAL, "도박사의 주사위", "중앙에서 눈에 따른 행마 변화를 봅니다.",
        ["첫 주사위와 이동 후보 대조", "다음 턴의 주사위 갱신"],
        [GAMBLER:27], [], [PAWN:44]),
    board!("pt-swaps-reposition", GOAL, "역병 위의 위치 교환", "적 폰이 선 역병 칸에서 교환과 재배치를 시험합니다.",
        ["교환 후 도착 기물의 페스트", "왕의 두 대상 선택과 취소"],
        [TEMPEST_KING:18, TYPHOON_KING:21, TYPHOON_PAWN:27, TELEPORTER:29], [], [TEMPEST_PAWN:35,ROOK:45,PAWN:37]),
    board!("pt-emperor-absorb", GOAL, "황제의 흡수", "바로 앞 룩을 잡아 직선 행마를 얻습니다.",
        ["선공권과 룩 흡수", "흡수 직후 두 칸 전진"],
        [EMPEROR:27], [], [ROOK:35]),
    board!("pt-banquet-lords", FEAST, "연회의 주인", "영주들과 손님 사이에 시체를 배치했습니다.",
        ["시체 포획 후 연회 효과", "영원한 손님의 상태 변화"],
        [SMILING_KING:18, TOAST_LORD:20, ECSTATIC_LORD:22, ETERNAL_GUEST:26, CORPSE:27], [ROOK:19], [CORPSE:29,CORPSE:35,PAWN:45]),
    board!("pt-banquet-ladies", FEAST, "귀부인의 희생", "아군 폰과 적 폰을 나란히 두고 희생을 시도합니다.",
        ["아군 폰의 시체 전환", "초대 후 허기 대상 선택"],
        [MASKED_LADY:17, RED_LADY:19, BANQUET_LADY:21, INVITING_LADY:23], [PAWN:16,PAWN:18,PAWN:20,PAWN:22], [PAWN:27,PAWN:29]),
    board!("pt-banquet-carts", FEAST, "시체 운반과 만찬", "수레 앞에 시체와 영원한 손님이 있습니다.",
        ["시체를 거둔 뒤 보유량", "만찬 대상과 행마권 변화"],
        [BUTCHER_CART:17, FUNERAL_CART:19, FEAST_CART:21], [ETERNAL_GUEST:28], [CORPSE:25,CORPSE:27,CORPSE:29]),
    board!("pt-slaughter-plague", FEAST, "살육의 수레 · 시체 투척", "시체자루 2개로 다섯 종류의 칸에 역병을 시험합니다.",
        ["빈칸과 시체 칸에 남는 역병", "아군 폰과 적 룩의 식재료·페스트", "가호 폰의 가호 소모와 역병 차단"],
        [SLAUGHTER_CART:27], [PAWN:25], [CORPSE:29,ROOK:51,PAWN:30]),
    board!("pt-banquet-priests-dancers", FEAST, "사제와 무희의 식사", "사제의 대각선과 무희의 정면에 시체가 있습니다.",
        ["식사 후 광기와 죄책감", "사제의 행마권과 마나", "유혹 후 광기 대상 선택"],
        [INTOXICATED_PRIEST:16, FEAST_PRIEST:18, LOCUST_HIGH_PRIEST:20, HUNGER_PRIEST:22, FRENZIED_DANCER:32, MASKED_DANCER:34, ECSTATIC_DANCER:36, TEMPTING_DANCER:38], [], [CORPSE:25,CORPSE:27,CORPSE:29,CORPSE:31,CORPSE:40,CORPSE:42,CORPSE:44,CORPSE:46,PAWN:37]),
    board!("pt-banquet-followers", FEAST, "추종자의 행렬", "끝줄 직전의 추종자와 시체 포획을 비교합니다.",
        ["끝줄 진입 후 적 지정", "폭식 후 무료 이동"],
        [PROCESSION_FOLLOWER:49, HUNGRY_FOLLOWER:51, GLUTTON_FOLLOWER:27, INVITING_FOLLOWER:54], [], [ROOK:36,CORPSE:35,CORPSE:43]),
    board!("pt-direct-shooting", SHOT, "직사 사격", "사수별로 정면에 표적을 세웠습니다.",
        ["사격 후 사수의 위치 유지", "재사용 대기와 두 번째 표적"],
        [PISTOL_INFANTRY:24, RIFLEMAN:25, COMMANDO:26, ELITE_COMMANDO:27, SNIPER:28, MARKSMAN:29], [], [PAWN:32,PAWN:33,PAWN:34,PAWN:35,PAWN:36,PAWN:37,ROOK:45]),
    board!("pt-commanders-ward", SHOT, "정찰과 가호", "정찰병을 겨눈 룩과 지휘관의 사선을 비교합니다.",
        ["첫 피격으로 사라지는 가호", "두 지휘관의 사격 대상"],
        [SCOUT:25, SPECIAL_COMMANDER:27, SHADOW_COMMANDER:29], [], [ROOK:41,PAWN:35,PAWN:37]),
    board!("pt-blast-mortar", SHOT, "박격포와 폭발탄", "직선과 비스듬한 포격 지점에 표적을 모았습니다.",
        ["박격포의 최소 거리와 대기", "폭발 주변 피해와 쌍포 범위"],
        [MORTAR:24, TANK:26, HE_TANK:28, DOUBLE_BARREL:30], [], [PAWN:48,PAWN:34,ROOK:42,PAWN:44,ROOK:52,PAWN:47,ROOK:55]),
    board!("pt-penetration-tanks", SHOT, "관통탄과 파편탄", "각 전차 앞에 표적 두 기를 일렬로 세웠습니다.",
        ["선두를 관통한 뒤의 피해", "파편탄의 후방 피해 범위"],
        [AP_TANK:26, FRAGMENT_TANK:29], [], [PAWN:34,ROOK:42,PAWN:45,ROOK:53]),
    board!("pt-drones-fallout", SHOT, "드론과 방사성 낙진", "자폭과 사격을 기존 낙진 옆에서 비교합니다.",
        ["자폭 범위와 아군 피해", "낙진 위 턴 종료와 소멸 시점"],
        [DRONE:24, C4_DRONE:26, MACHINE_GUN_DRONE:28, GRENADE_LAUNCHER_DRONE:30, TACTICAL_NUKE_DRONE:19], [], [PAWN:32,PAWN:34,PAWN:36,PAWN:46,ROOK:27]),
    board!("pt-stealth-warehouse", SHOT, "은신과 창고", "은신 기물의 노출과 고정 기물의 차이를 봅니다.",
        ["적군 시점의 은신 표시", "창고의 이동 제한과 피격"],
        [PHANTOM_SCOUT:25, STEALTH_BISHOP:27, WAREHOUSE:29], [], [ROOK:49,ROOK:51,ROOK:45]),
    board!("pt-killer-queen", BOSS, "킬러 퀸의 폭약", "인접한 폰 뒤에 룩을 세웠습니다.",
        ["폭약 설치 전 기폭 제한", "기폭 후 인접 룩과 본체 체력"],
        [KILLER_QUEEN:27], [], [PAWN:35,ROOK:43]),
    board!("pt-nova-phoenix", BOSS, "노바 피닉스의 부화", "체력 1인 본체를 룩 한 번으로 공격할 수 있습니다.",
        ["적군으로 시작해 룩으로 본체 타격", "알의 남은 턴과 부화 후 체력"],
        [NOVA_PHOENIX:27], [], [ROOK:43,PAWN:28]),
    board!("pt-pregnant-ghost", BOSS, "유령의 불평등 교환", "시체 한 구와 교환할 적 폰을 준비했습니다.",
        ["교환 시 시체와 적 제거", "이동 후 출발 칸의 시체"],
        [PREGNANT_GHOST:27], [], [CORPSE:26,PAWN:43]),
    board!("pt-vampire", BOSS, "뱀파이어의 흡혈", "나이트 거리의 슬라임을 노립니다.",
        ["흡혈 전후 두 기물의 체력", "빈칸의 대상 지정 제한"],
        [VAMPIRE:27], [], [SLIME:44]),
    board!("pt-dimensional-guerrilla", BOSS, "차원 게릴라의 공간 확장", "가장자리에서 바깥 공간으로 진입합니다.",
        ["확장 직후 새 이동 칸", "이중 행동과 공간 만료"],
        [DIMENSIONAL_GUERRILLA:4], [], [PAWN:35]),
    board!("pt-the-world", BOSS, "더 월드의 시간 정지", "정지한 상대의 행동과 재사용 시점을 봅니다.",
        ["시간 정지 직후 남은 행동", "정지 해제와 재시전 제한"],
        [THE_WORLD:27], [], [ROOK:43]),
    board!("pt-hand-and-mono-normals", BOSS, "더 핸드와 모노피스", "슬라임을 당길 직선과 방벽 건설 자리를 비웠습니다.",
        ["공간 삭제 후 인접 소멸", "경비병의 방벽 건설", "슬라임 분열과 몬스터 충격"],
        [THE_HAND:27, GUARDSMAN:29, BARRIER:31, SLIME:25, MONSTER:20], [PAWN:18], [SLIME:51,ROOK:41,PAWN:19,PAWN:30]),
    board!("pt-tribal-dictator", BOSS, "부족 독재자의 탄창", "정면 룩을 겨누고 사격과 장전을 반복합니다.",
        ["첫 사격 후 탄약과 흡수 행마", "빈 탄창에서 재장전"],
        [TRIBAL_DICTATOR:27], [], [ROOK:35,ROOK:43]),
    board!("pt-relics-tactical", RULE, "전술 유물 연계", "알레킨의 포대 · 전선 도약 · 변칙 기습 · 선봉의 광기",
        ["룩과 퀸의 무료 교환", "폰 사이의 나이트 도약", "연속 포획과 적 직선 이동 후 기습"],
        [ROOK:19, QUEEN:27, KNIGHT:21, PAWN:20], [PAWN:22,PAWN:24,PAWN:26], [PAWN:33,PAWN:42,ROOK:49], [AlekhineBattery,FrontlineLeap,IrregularAmbush,VanguardFrenzy]),
    board!("pt-relics-summon", RULE, "소환과 추방", "결사대의 깃발 · 세포 분열 · 환각의 증원 · 복장 불량",
        ["적 비숍과 나이트의 개막 추방", "전진한 폰의 포획과 임시 폰", "a1을 비워 증원 대기"],
        [PAWN:18, KING:6], [PAWN:20], [BISHOP:40,KNIGHT:42,PAWN:35,ROOK:37], [DesperationBanner,CellDivision,PhantomReinforcements,DressCode]),
    board!("pt-arbiter-mana-edge", RULE, "아비터와 마나 경계", "행마 비용 ±3과 최대 마나 +1을 가진 개체를 비교합니다.",
        ["폰의 무료 이동과 룩의 추가 비용", "나이트 생존 시 최대 마나", "아비터 적용 후 턴 종료"],
        [PAWN:18, ROOK:20, KNIGHT:22], [], [PAWN:27,ROOK:44]),
];

impl PlaytestPresetEntry {
    pub fn build(&self, enemy: bool) -> Result<ExpeditionDebugConfig, String> {
        if enemy && !self.supports_mirror {
            return Err("아군 원정 효과 전용 프리셋입니다.".into());
        }
        let position = |cell| battle_position(if enemy { cell } else { 63 - cell }).unwrap();
        let mut config = ExpeditionDebugConfig {
            seed: 1,
            floor: 1,
            relics: self.relics.to_vec(),
            ..Default::default()
        };
        let mut roster = DebugRosterEdit {
            replace_all: true,
            ..Default::default()
        };
        let mut board = CustomEncounterSpec {
            enemies: vec![],
            royal_id: 0,
            additional_royal_ids: vec![],
            enemy_statuses: vec![],
            cell_effects: vec![],
            mana: Some(if self.id == "pt-arbiter-mana-edge" {
                BASE_MANA
            } else {
                12
            }),
        };
        let featured = self
            .covered_pieces
            .iter()
            .copied()
            .zip(self.cells.iter().copied());
        let team = featured.chain(self.allies.iter().copied());
        // Boss AI takes its policy from the encounter royal.
        let royal = if self.boss {
            self.covered_pieces[0]
        } else {
            p::KING
        };
        let fallback_king = (!self.covered_pieces.contains(&royal)).then_some((p::KING, 7));
        let team = team.chain(fallback_king);
        let opposition = self.opponents.iter().copied().chain([(p::KING, 56)]);
        for (featured, (kind, cell)) in team
            .map(|p| (true, p))
            .chain(opposition.map(|p| (false, p)))
        {
            let at = position(cell);
            let neutral = matches!(kind, p::CORPSE | p::BARRIER);
            let ally = featured != enemy && !neutral;
            let is_royal = kind == if featured { royal } else { p::KING };
            let phoenix = kind == p::NOVA_PHOENIX;
            let id = if ally {
                let id = 1 + roster.upsert.len() as PieceId;
                if is_royal {
                    roster.king_id = Some(id);
                }
                let mut random_abilities = vec![];
                if self.id == "pt-arbiter-mana-edge" && !is_royal {
                    random_abilities.push(match kind {
                        p::PAWN => RandomAbilityId::MoveManaMinus3,
                        p::ROOK => RandomAbilityId::MoveManaPlus3,
                        _ => RandomAbilityId::MaxManaPlus1,
                    });
                }
                if phoenix {
                    config.carried_health.insert(id, (1, 4));
                }
                roster.upsert.push(DebugRosterPiece {
                    id,
                    kind,
                    origin: None,
                    position: Some(DebugPosition {
                        file: at.file,
                        rank: at.rank,
                    }),
                    random_abilities,
                });
                id
            } else {
                let id = FIRST_ENCOUNTER_PIECE_ID + board.enemies.len() as PieceId;
                if is_royal {
                    board.royal_id = id;
                }
                board.enemies.push(DebugEnemyPiece {
                    id,
                    kind,
                    position: at,
                    neutral,
                    hp: phoenix.then_some(1),
                    max_health: phoenix.then_some(4),
                    attack: None,
                });
                id
            };
            let status = match (self.id, kind) {
                (_, p::SLAUGHTER_CART) => Some((StatusId::CorpseBags, 2)),
                (_, p::FEAST_CART) => Some((StatusId::CorpseBags, 1)),
                ("pt-slaughter-plague", p::PAWN) if !featured => Some((StatusId::Ward, 1)),
                ("pt-banquet-priests-dancers", _) if featured && !is_royal => {
                    Some((StatusId::Madness, 1))
                }
                _ => None,
            };
            if let Some((status, stacks)) = status {
                let statuses = if ally {
                    &mut config.statuses
                } else {
                    &mut board.enemy_statuses
                };
                statuses.push(DebugStatus {
                    id,
                    status,
                    stacks,
                    ignore_cap: false,
                });
            }
        }
        let effect = match self.id {
            "pt-swaps-reposition" => Some(("plague", 35)),
            "pt-drones-fallout" => Some(("fallout", 35)),
            _ => None,
        };
        if let Some((id, cell)) = effect {
            board.cell_effects.push(DebugCellEffect {
                cell: position(cell),
                id: id.into(),
            });
        }
        config.roster = Some(roster);
        config.map = Some(CustomActMap {
            boss_policy: CustomBossPolicy::Victory,
            nodes: vec![CustomMapNode {
                id: 0,
                row: 0,
                lane: 0,
                kind: NodeKind::Combat,
                next: vec![],
                spec: Some(NodeSpec::Battle(BattleSpec {
                    custom_encounter: Some(board),
                    arbiter: Some(self.id == "pt-arbiter-mana-edge"),
                    ..Default::default()
                })),
            }],
        });
        Ok(config)
    }
}

impl Game {
    pub fn start_playtest_preset(id: &str, enemy: bool) -> Result<Self, String> {
        let entry = PLAYTEST_PRESETS
            .iter()
            .find(|p| p.id == id)
            .ok_or("등록되지 않은 전투 프리셋입니다.")?;
        let mut game = Self::new_expedition_debugger(&entry.build(enemy)?)?;
        game.dispatch(Command::SelectNode { id: 0 })?;
        Ok(game)
    }
}

pub fn playtest_preset_catalog() -> serde_json::Value {
    let entries = PLAYTEST_PRESETS.iter().map(|entry| {
        let pieces: Vec<_> = entry
            .covered_pieces
            .iter()
            .map(|&kind| {
                let def = p::definition(kind).expect("registered preset piece");
                serde_json::json!({ "name": def.name, "key": def.key, "kind": kind })
            })
            .collect();
        serde_json::json!({
            "id": entry.id, "category": entry.category, "title": entry.title,
            "summary": entry.summary, "checklist": entry.checklist,
            "supports_mirror": entry.supports_mirror, "covered_pieces": pieces,
        })
    });
    serde_json::Value::Array(entries.collect())
}
