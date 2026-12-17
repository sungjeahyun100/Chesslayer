# 영구 성장 시스템 (Permanent Growth)

원정과 독립된 플레이어 영구 프로필(`Profile`), 영구 인벤토리, 시작 포지션, 합류 계약서/위치 교환서, 원정 정산 경계 및 저장 계약을 정의한다.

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
| `PermanentRewardGrant` | 멱등 보상 지급 번들 | `grant_id: String`, `pieces: Vec<PieceGrant>`, `join_shards`, `position_shards`, `join_contracts`, `position_swaps` |
| `ExpeditionSurvivor` | 승리 원정의 생존 기물 추출 스냅샷 | `source_piece_id`, `kind`, `random_abilities`, `royal`, `is_starting`, `from_permanent_inventory` |
| `ClearRewardPolicy` | 미확정 클리어 보상 규칙 분리 정책 | `candidate_count`, `include_royal`, `include_starting_pieces`, `include_deployed_owned_pieces`, `random_ability_policy` |
| `PendingClearReward` | 던전 클리어 보상 후보 및 수령 상태 | `expedition_id`, `dungeon_id`, `candidates: Vec<ClearRewardCandidate>`, `claimed: bool` |
| `ProfileSave` | 프로필 독립 저장 스키마 (`PROFILE_SCHEMA_VERSION = 3`) | `header`, `revision`, `currencies`, `inventory`, `starting_position`, `pending_clear_reward`, `applied_transactions` |

### 기물 정의와 보유 인스턴스 분리

기물 정의(`PieceType` / `PieceKey`)와 개별 보유 인스턴스(`OwnedPieceId`)를 분리한다. 같은 종류의 기물(예: 나이트 2기)을 보유해도 각각 고유한 `OwnedPieceId`를 부여해 인벤토리와 `StartingSlot`에서 충돌 없이 구분한다.

### 원정 측 정산·이력 타입 (`crates/chesslayer/src/game.rs`)

| 타입 | 역할 | 주요 필드 |
| --- | --- | --- |
| `RecruitedPieceRecord` | 원정 내 영입 사실 기록 | `piece_id`, `kind`, `source: RecruitmentSource` (`BattleCapture` / `Rest` / `Shop` / `Event` / `Direct`) |
| `ExpeditionSummary` | 원정 종료 정산 입력 요약 | `expedition_id`, `settlement_id` (`"expedition:<id>"`), `outcome`, `is_product_run`, `dungeon_ids`, `recruited_pieces` |

## 3. API 사용법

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
    join_contracts: 1,
    position_swaps: 1,
})?;
let knight_id = receipt.registered_piece_ids[0];

// 2) 합류 계약서 사용: 검증 성공 시에만 1장 소모
let policy = FormationPolicy::default();
profile.use_join_contract(knight_id, Position::new(1, 7), &policy, Some("req-join-1"))?;

// 3) 위치 교환서 사용: 빈 칸 이동 또는 두 기물 교환 (동일 칸 등 무효 요청은 미소모)
profile.use_position_swap(Position::new(3, 7), Position::new(3, 6), &policy, Some("req-swap-1"))?;

// 4) 영구 시작 포지션과 보유 랜덤 능력으로 던전 원정 시작 (원정 상태는 프로필과 독립)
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

### WASM API (`crates/chesslayer-web/src/lib.rs`)

- `new WebProfile()` / `WebProfile.restore_state(saved)` / `profile.export_state()` / `profile.snapshot()`
- `profile.use_join_contract(BigInt(ownedPieceId), cell, requestId)`
- `profile.use_position_swap(fromCell, toCell, requestId)`
- `profile.apply_reward_grant(grantJson)` — `{ grant_id, pieces: [{ key, random_abilities?, source? }], join_shards, position_shards, join_contracts, position_swaps }`
- `profile.prepare_clear_reward(game)` / `profile.claim_clear_reward(expeditionId, sourcePieceId)`
- `WebGame.start_dungeon_with_profile(seed, dungeonId, profile, expeditionId)` / `WebGame.start_chronicle_with_profile(seed, profile, expeditionId)`
- `game.expedition_summary()`

## 4. 저장 분리 및 불일치·중복 방지 계약

- **논리적 저장 분리**:
  - 영구 프로필: `localStorage` 키 `chesslayer.profile.v1` (`web/src/game/profileSaveAdapter.ts`), 독립 스키마 버전 `PROFILE_SCHEMA_VERSION = 3`.
  - 진행 중인 원정: `localStorage` 키 `chesslayer.run.v2` (`web/src/game/runSaveAdapter.ts`), 원정 스키마 `SCHEMA_VERSION = 8`, `RULESET_ID = "chesslayer-r12"`.
  - 원정 규칙(`RULESET_ID`)이나 원정 저장 포맷이 바뀌어도 `ProfileSave`는 별도 스키마로 보존된다.
- **불일치 및 중복 처리 방지**:
  - `Profile::use_join_contract`, `Profile::use_position_swap`, `Profile::apply_reward_grant`, `Profile::prepare_clear_reward`, `Profile::claim_clear_reward`는 모든 검증(보유 여부, 배치 중복, 재화 잔량, 좌표 유효성, 정책, `request_id`/`grant_id`/`clear_reward:<expedition_id>` 중복)을 통과한 뒤에만 상태를 변경한다.
  - `Profile::prepare_clear_reward`는 동일 `expedition_id`의 `pending_clear_reward`가 이미 존재하면 재추첨 없이 기존 후보를 반환하며, `Game::finish_boss`는 최종 승리(`RewardContinuation::Victory`) 시 사망 기물을 부활시키지 않아 `Game::surviving_pieces()`에 생존 기물만 포함된다.
  - `applied_transactions` 집합을 `ProfileSave`에 영속화하므로, 원정 저장이 실패·롤백되거나 보상 정산이 재시도되어도 동일한 `grant_id`/`request_id`/`clear_reward:<expedition_id>`로 보상이나 소모가 중복 적용되지 않는다.
  - 웹 저장 훅(`web/src/game/useProfileStorage.ts`)은 변경 직전 `export_state()`를 백업하고, 직렬화된 저장 큐에서 `adapter.save()`가 실패하면 메모리 내 `WebProfile`을 직전 상태로 즉시 롤백한다.
  - 원정 상태와 영구 프로필이 각각 별도 키에 저장되므로, 한쪽만 저장 실패하는 경우에도 `settlement_id` 멱등 키와 롤백으로 복제/유실을 방지한다. 추후 브라우저 다중 키 트랜잭션이 필요해지면 `ProfileSaveAdapter`와 `RunSaveAdapter`를 단일 IndexedDB 트랜잭션 어댑터로 교체할 수 있다.

## 5. 미확정 게임 규칙 (미결 사항)

아래 규칙은 기획 확정 전까지 임의로 고정하지 않았으며, 공용 기반과 정책 훅(`FormationPolicy`, `ClearRewardPolicy`, `RandomAbilityPolicy`, `ExpeditionSummary`, `apply_reward_grant`)만 제공한다.

1. **생존 기물 3기 미만일 때의 보상 처리**: `ClearRewardPolicy::candidate_count`는 최대 3기이며 생존 기물이 3기 미만이면 남은 생존 기물 수만큼 후보로 제시된다(0기이면 자동 완료 처리). 별도 보정 규칙은 미확정.
2. **킹/로얄·시작 기물·외부 투입 기물의 보상 후보 포함 여부**: `ClearRewardPolicy`에서 `include_royal`, `include_starting_pieces`, `include_deployed_owned_pieces`를 기본 `true`로 분리해 추후 조정할 수 있다.
3. **강화된 기물의 강화 상태 및 랜덤 특수능력 계승·생성 시점**: 현행 `OwnedPiece`와 `StartingSlot`은 기본 `PieceType`과 `random_abilities`를 보관하며, 원정 중 승격/강화 이월 여부 및 랜덤 특수능력 생성 시점(`RandomAbilityPolicy`)은 미확정.
4. **원정 실패 시 기물 획득 여부**: 패배 시 영구 인벤토리 반출 또는 부분 보상 지급 여부 미확정.
5. **시작 기물의 최대 개수**: `FormationPolicy::max_pieces`가 `None`으로 열려 있음.
6. **시작 포지션의 허용 배치 범위**: `FormationPolicy::allowed_ranks`가 `None`으로 열려 있으며 현재는 기술적 8×8 보드 범위만 검증함.
7. **동일 기물의 중복 배치 가능 여부**: `FormationPolicy::allow_duplicate_kinds`가 `true`로 열려 있음.
8. **시작 기물 제거 및 재배치 정책**: 현재는 합류 계약서(추가)와 위치 교환서(이동·교환)만 제공하며 제거/교체 UI 및 정책은 미확정.
9. **던전별 계약서 지급량**: 던전/보스 클리어 시 합류 계약서·위치 교환서 지급 수량 미확정(현재 자동 지급 규칙 없음).
