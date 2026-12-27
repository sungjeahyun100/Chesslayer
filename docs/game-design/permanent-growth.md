# 영구 성장 시스템 (Permanent Growth)

원정과 독립된 플레이어 영구 프로필(`Profile`), 영구 인벤토리, 무상 시작 포지션 편성, 던전 클리어 보상, 제물방·강화방·메인 허브 및 저장 계약을 정의한다.

원정 저장은 규칙 버전에 맞춰 불러온다. 기물 통합 전 영구 프로필을 복원할 때 국무총리와 켄타우로스는 각각 더블 킹과 로열나이트로 옮긴다. 독립 신성의 알과 태풍은 보유 목록, 편성, 미수령 보상에서 제외한다. 해당 기물이 로얄 슬롯을 사용했다면 그 칸에 기본 킹을 배치한다. [프로필 복원](../../crates/chesslayer/src/profile/state.rs)

## 0. 메인 허브 및 전체 플레이 순환

- **메인 허브 (`MainHubScreen`)**: 시작 진형 체스 보드(`HubFormationBoard`)와 **던전**, **인벤토리**, **도감**, **설정** 메뉴로 구성된다. 빈 칸을 선택해 보유 기물을 배치하고, 배치 기물을 선택해 이동·교환·교체하거나 배치를 해제한다.
- **영구 인벤토리 화면 (`InventoryScreen`)**: 획득한 기물을 8×8 체스 보드(64칸 초과 시 페이지네이션, 저장 수량 제한 없음)로 표시하고, 기물 종류·행마법·고유 특수능력·쿨타임·개체별 랜덤 특수능력·기물 점수 및 `PieceInspectionScreen` 상세창을 제공한다. 합류 탭에서는 인벤토리와 부대 보드를 함께 표시하고 드래그 또는 클릭으로 편성한다. 제물방 탭에서 랜덤 특수능력을 재추첨하고 강화방 탭에서 기물을 강화한다.
- **설정 메뉴**: `개발자 모드`, `원정 레코드` (`expedition-debugger.html`), `전투 레코드` (`battle-simulator.html`), `기물 테스트`, `타이틀 화면으로 돌아가기`에 접근한다.

## 1. 책임 분리와 의존 방향

- **영구 프로필 (`crates/chesslayer/src/profile.rs`)**: 계정 단위의 영구 인벤토리(`PermanentInventory`), 시작 포지션(`StartingPosition`), 영구 재화(`ProfileCurrencies`), 중복 처리 방지 거래 기록(`applied_transactions`)을 소유한다.
- **원정 상태 (`crates/chesslayer/src/game.rs`)**: 단일 원정(`Game`)의 `expedition_id`, 원정 중 영입 이력(`recruited_pieces`), 전투 로스터(`Battle`), 강화·상태이상·피해·사망, 원정용 인벤토리(`Inventory`), 지도/노드 진행 상태를 소유한다.
- 원정 시작 시 `StartingPosition::materialize_roster()`가 슬롯을 독립된 `PlayerPiece` 인스턴스로 복제·생성한다. 따라서 원정 중 발생한 피해, 사망, 이동, 승격/강화, 영입, 소모품 사용은 `Profile`에 직접 반영되지 않는다.
- 원정 종료 결과 요약(`Game::expedition_summary()`)은 사실 기록만 생성하며, 실제 영구 인벤토리 등록 및 재화 지급(`Profile::apply_reward_grant()`)은 분리되어 있다.

## 2. 데이터 모델

### Rust 핵심 타입 (`crates/chesslayer/src/profile.rs`, `profile/state.rs`)

| 타입 | 역할 | 주요 필드 |
| --- | --- | --- |
| `Profile` | 영구 프로필 루트 | `revision`, `currencies`, `inventory`, `starting_position`, `pending_clear_reward`, `applied_transactions` |
| `PermanentInventory` | 보유 기물 보관소 | `next_piece_id: OwnedPieceId` (`u64`, 1부터 증가), `pieces: BTreeMap<OwnedPieceId, OwnedPiece>` (보관 수량 상한 없음) |
| `OwnedPiece` | 개별 보유 기물 인스턴스 | `id: OwnedPieceId`, `kind: PieceType`, `random_abilities: Vec<RandomAbilityId>`, `permanent_enhancement: PermanentEnhancement`, `source: Option<AcquisitionSource>` |
| `StartingPosition` | 시작 포지션 | `slots: Vec<StartingSlot>` (초기값은 d1 퀸 + e1 킹 로얄) |
| `StartingSlot` | 시작 배치 슬롯 | `position: Position`, `kind: PieceType`, `owned_piece_id: Option<OwnedPieceId>`, `royal: bool` |
| `FormationPolicy` | 미확정 편성 규칙용 정책 훅 | `max_pieces: Option<usize>`, `allowed_ranks: Option<Vec<i32>>`, `allow_duplicate_kinds: bool` |
| `ProfileCurrencies` | 영구 재화 | `join_shards: u32` (합류 조각), `position_shards: u32` (위치 조각), `join_contracts: u32` (합류 계약서), `position_swaps: u32` (위치 계약서/교환서) |
| `ShardKind` / `ContractKind` | 제물·교환 자원 식별자 | `JoinShard` / `PositionShard`, `JoinContract` / `PositionContract` |
| `ContractExchangeRates` | 계약서 교환 비용 설정 | `join_contract_cost: 50`, `position_contract_cost: 30` (`ProfileSnapshot::exchange_rates`에 노출) |
| `RerollAbilityResult` | 제물방 재추첨 결과 | `target_piece_id`, `sacrificed_piece_id`, `sacrificed_key`, `sacrificed_name`, `previous_abilities`, `new_abilities` |
| `SacrificeResult` / `ContractExchangeResult` | 기존 조각 지급·교환 API 결과 | `sacrificed_piece_id`, `shard_kind`, `shard_amount` / `contract`, `shards_spent`, `contracts_gained` |
| `PermanentRewardGrant` | 멱등 보상 지급 번들 | `grant_id: String`, `pieces: Vec<PieceGrant>`, `join_shards`, `position_shards`, `join_contracts`, `position_swaps` |
| `ExpeditionSurvivor` | 승리 원정의 생존 기물 추출 스냅샷 | `source_piece_id`, `kind`, `random_abilities`, `royal`, `is_starting`, `from_permanent_inventory` |
| `ClearRewardPolicy` | 미확정 클리어 보상 규칙 분리 정책 | `candidate_count`, `include_royal`, `include_starting_pieces`, `include_deployed_owned_pieces`, `random_ability_policy` |
| `PendingClearReward` | 던전 클리어 보상 후보 및 수령 상태 | `expedition_id`, `dungeon_id`, `candidates: Vec<ClearRewardCandidate>`, `claimed: bool` |
| `ProfileSave` | 원정과 독립된 프로필 저장 스키마 | `header`, `revision`, `currencies`, `inventory`, `starting_position`, `pending_clear_reward`, `applied_transactions` |

### 기물 정의와 보유 인스턴스 분리

기물 정의(`PieceType` / `PieceKey`)와 개별 보유 인스턴스(`OwnedPieceId`)를 분리한다. 같은 종류의 기물(예: 나이트 2기)을 보유해도 각각 고유한 `OwnedPieceId`를 부여해 인벤토리와 `StartingSlot`에서 충돌 없이 구분한다.

### 원정 측 정산·이력 타입 (`crates/chesslayer/src/game.rs`)

| 타입 | 역할 | 주요 필드 |
| --- | --- | --- |
| `RecruitedPieceRecord` | 원정 내 영입 사실 기록 | `piece_id`, `kind`, `source: RecruitmentSource` (`BattleCapture` / `Rest` / `Shop` / `Event` / `Direct`) |
| `ExpeditionSummary` | 원정 종료 정산 입력 요약 | `expedition_id`, `settlement_id` (`"expedition:<id>"`), `outcome`, `is_product_run`, `dungeon_ids`, `recruited_pieces` |

## 3. API 사용법

### 시작 포지션 편성

- 보유 기물의 합류, 빈 칸 이동, 두 기물의 위치 교환, 덮어쓰기 교체, 배치 해제 비용은 모두 0이다.
- `FormationPolicy::default()`는 아군 1~2랭크(`cell 48..64`)의 16칸과 동일 종류 기물의 중복 편성을 허용한다. `max_pieces` 상한은 빈 칸에 슬롯을 추가할 때 적용한다.
- `royal: true` 슬롯은 기물과 함께 이동하거나 교환할 수 있다. 교체 또는 배치 해제 요청은 `ProfileError::CannotRemoveRoyal`을 반환한다.
- 교체되거나 해제된 보유 기물은 기존 ID로 인벤토리에 남는다. d1 퀸처럼 `owned_piece_id: None`인 기본 기물은 인벤토리에 새로 등록한다.

### 제물방 랜덤 특수능력 재추첨

- 보드에서 인벤토리 기물 1기를 대상으로 선택한다. 시작 포지션 배치 여부와 관계없이 대상을 고를 수 있다. 제물은 대상과 다른 미배치 기물 1기다.
- `Profile::reroll_random_abilities(target_piece_id, sacrifice_piece_id, seed, request_id)`가 제물 소멸과 대상 능력 교체를 한 번에 처리한다. 규칙 검증에 실패하면 프로필 상태를 변경하지 않는다.
- `content::random_abilities::ALL`에서 대상의 기존 능력 개수만큼 중복 없이 추첨한다. 능력이 없으면 1개를 부여하고, 기존 개수가 풀 크기를 넘으면 풀 크기를 적용한다. 1개를 추첨할 때 풀에 2개 이상 있으면 직전 능력을 후보에서 제외한다.
- 동일한 프로필 상태와 시드는 동일한 결과를 낸다. 제물방은 확정 전에 제물의 영구 소멸을 안내하고, 저장 성공 후 변경 전후의 능력과 소멸한 제물을 표시한다.

### Rust API

```rust
use chesslayer::content::dungeons::OPENING_ID;
use chesslayer::content::pieces::KNIGHT;
use chesslayer::game::Game;
use chesslayer::profile::{
    FormationPolicy, PermanentRewardGrant, PieceGrant, Profile,
};
use chesslayer::Position;

let mut profile = Profile::new();

// 1) 멱등 보상/기물 지급 (grant_id 중복 시 Err(ProfileError::DuplicateTransaction))
let receipt = profile.apply_reward_grant(PermanentRewardGrant {
    grant_id: "expedition:run-1".into(),
    pieces: vec![PieceGrant::new(KNIGHT, None)],
    join_shards: 0,
    position_shards: 0,
    join_contracts: 0,
    position_swaps: 0,
})?;
let knight_id = receipt.registered_piece_ids[0];

// 2) 보유 기물을 빈 칸에 합류시키거나 비로얄 기물과 무상 교체
let policy = FormationPolicy::default();
profile.use_join_contract(knight_id, Position::new(1, 7), &policy, Some("req-join-1"))?;

// 3) 빈 칸 이동 또는 두 기물의 위치 교환
profile.use_position_swap(Position::new(3, 7), Position::new(3, 6), &policy, Some("req-swap-1"))?;

// 4) 이동한 기본 퀸의 배치를 해제해 영구 인벤토리에 등록
profile.return_starting_piece(Position::new(3, 6), Some("req-return-1"))?;

// 5) 영구 시작 포지션과 보유 랜덤 능력으로 던전 원정 시작
let game = Game::new_dungeon_with_profile(
    42,
    OPENING_ID,
    &profile,
    Some("run-2".into()),
)?;
let summary = game.expedition_summary();
```

### 랜덤 특수능력 추가 방법 (`crates/chesslayer/src/content/random_abilities.rs`)

1. `RandomAbilityId` enum에 변형을 추가한다(`#[serde(rename_all = "snake_case")]`).
2. `RandomAbilityEffect`에 필요한 효과 변형이 없으면 추가하고, `battle/mana.rs` 등 해당 규칙 계층에서 `piece_random_abilities`를 통해 해석한다.
3. `ALL` 상수 슬라이스에 `RandomAbilityDefinition`(키·아이콘·이름·설명·효과)을 등록한다.
4. 생성 확률·개수·부여 시점 규칙은 `RandomAbilityPolicy`에 분리해 관리한다.

### 영구 자원 추가 및 비용 조정 방법 (`crates/chesslayer/src/profile.rs`)

1. 새로운 계정 단위 영구 자원을 추가할 때는 `ProfileCurrencies`에 필드를 추가하고 `ProfileCurrenciesSave`/`Profile::restore_state` 및 `PermanentRewardGrant`/`SettlementReceipt`와 동기화한다.
2. 기존 계약서·조각 잔량은 `ProfileCurrencies`가 보존한다. `ContractExchangeRates`, 조각 지급 API와 교환 API는 기존 호출과의 호환을 위해 남아 있다.

### WASM API (`crates/chesslayer-web/src/lib.rs`)

- `new WebProfile()` / `WebProfile.restore_state(saved)` / `profile.export_state()` / `profile.snapshot()`
- `profile.use_join_contract(BigInt(ownedPieceId), cell, requestId)` — 무상 합류 또는 교체
- `profile.use_position_swap(fromCell, toCell, requestId)` — 무상 이동 또는 위치 교환
- `profile.return_starting_piece(cell, requestId)` — 무상 배치 해제
- `profile.apply_reward_grant(grantJson)` — `{ grant_id, pieces: [{ key, random_abilities?, source? }], join_shards, position_shards, join_contracts, position_swaps }`
- `profile.prepare_clear_reward(game)` / `profile.claim_clear_reward(expeditionId, sourcePieceId)`
- `profile.reroll_random_abilities(BigInt(targetPieceId), BigInt(sacrificePieceId), seed, requestId)` — `{ result, snapshot }` 반환. `seed` 생략 시 프로필 리비전과 기물 ID로 결정
- `WebGame.start_dungeon_with_profile(seed, dungeonId, profile, expeditionId)` / `WebGame.start_chronicle_with_profile(seed, profile, expeditionId)`
- `game.expedition_summary()`

## 4. 저장 분리 및 불일치·중복 방지 계약

- **논리적 저장 분리**:
  - 영구 프로필: `localStorage` 키 `chesslayer.profile.v1` (`web/src/game/profileSaveAdapter.ts`), 현재 형식은 `PROFILE_SCHEMA_VERSION = 4`이며, 기존 v3 저장은 복원 시 마이그레이션한다. 무상 편성 전환은 저장 필드와 스키마 버전을 유지한다.
  - 진행 중인 원정: `localStorage` 키 `chesslayer.run.v2` (`web/src/game/runSaveAdapter.ts`), 원정 스키마 `SCHEMA_VERSION = 8`, `RULESET_ID = "chesslayer-r14"`.
  - 원정 규칙(`RULESET_ID`)이나 원정 저장 포맷이 바뀌어도 `ProfileSave`는 별도 스키마로 보존된다.
- **불일치 및 중복 처리 방지**:
  - 편성 API는 명령별로 보유·배치 상태, 좌표·편성 정책, 로얄 보호 및 `request_id` 중복을 검증한다. 재화 검사는 교환과 같이 재화를 사용하는 API에서 수행한다.
  - `Profile::prepare_clear_reward`는 동일 `expedition_id`의 `pending_clear_reward`가 이미 존재하면 재추첨 없이 기존 후보를 반환하며, `Game::finish_boss`는 최종 승리(`RewardContinuation::Victory`) 시 사망 기물을 부활시키지 않아 `Game::surviving_pieces()`에 생존 기물만 포함된다.
  - `applied_transactions` 집합을 `ProfileSave`에 영속화하므로 동일한 `grant_id`, `request_id`, `clear_reward:<expedition_id>`의 보상·편성·재추첨 요청을 중복 적용하지 않는다.
  - 웹 저장 훅(`web/src/game/useProfileStorage.ts`)은 변경 직전 `export_state()`를 백업하고, 직렬화된 저장 큐에서 `adapter.save()`가 실패하면 메모리 내 `WebProfile`을 직전 상태로 즉시 롤백한다.
  - 원정 상태와 영구 프로필이 각각 별도 키에 저장되므로, 한쪽만 저장 실패하는 경우에도 `settlement_id` 멱등 키와 롤백으로 복제/유실을 방지한다. 추후 브라우저 다중 키 트랜잭션이 필요해지면 `ProfileSaveAdapter`와 `RunSaveAdapter`를 단일 IndexedDB 트랜잭션 어댑터로 교체할 수 있다.

## 5. 미확정 게임 규칙 (미결 사항)

아래 규칙은 기획 확정 전까지 임의로 고정하지 않았으며, 공용 기반과 정책 훅(`FormationPolicy`, `ClearRewardPolicy`, `RandomAbilityPolicy`, `PermanentEnhancementPolicy`, `ContractUsePolicy`, `ExpeditionSummary`, `apply_reward_grant`)만 제공한다.

1. **생존 기물 3기 미만일 때의 보상 처리**: `ClearRewardPolicy::candidate_count`는 최대 3기이며 생존 기물이 3기 미만이면 남은 생존 기물 수만큼 후보로 제시된다(0기이면 자동 완료 처리). 별도 보정 규칙은 미확정.
2. **킹/로얄·시작 기물·외부 투입 기물의 보상 후보 포함 여부**: `ClearRewardPolicy`에서 `include_royal`, `include_starting_pieces`, `include_deployed_owned_pieces`를 기본 `true`로 분리해 추후 조정할 수 있다.
3. **영구 강화방 규칙 (`PermanentEnhancementPolicy`)**: 강화 방식, 필요 자원, 강화 단계, 기존 기물 테크트리·랜덤 특수능력·원정 내부 강화와의 관계는 미확정(`enhancement_enabled = false`, UI는 인벤토리 내 접근 경로와 `PermanentEnhancement` 구조체만 제공).
4. **계약서 원정·추가 사용 규칙 (`ContractUsePolicy`, `ContractUseContext`)**: 허브 편성은 무상이며, 원정 중 계약서 사용 및 추가 제한 규칙은 미확정(`expedition_item_bridge_enabled = false`).
5. **강화된 기물의 강화 상태 및 랜덤 특수능력 계승·생성 시점**: 현행 `OwnedPiece`와 `StartingSlot`은 기본 `PieceType`과 `random_abilities`를 보관하며, 원정 중 승격/강화 이월 여부 및 랜덤 특수능력 생성 시점(`RandomAbilityPolicy`)은 미확정.
6. **원정 실패 시 기물 획득 여부**: 패배 시 영구 인벤토리 반출 또는 부분 보상 지급 여부 미확정.
7. **던전별 계약서 및 조각 지급량**: 던전/보스 클리어 시 자동 지급 수량은 미확정이다.
