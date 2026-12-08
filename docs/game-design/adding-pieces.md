# 기물 추가

기물 정의는 해당 게임 모드에 두고 숫자 ID, Chesssembly 키, 표시 정보, 행마, AI 가치, 효과를 함께 관리한다. 복수귀는 `modes/avenger/content/pieces/`의 기물과 모드 간에 재사용할 수 있는 표준 기물 정의를 함께 등록한다. 합법 수 계산에는 `chessembly::Program`과 `Battle`을 사용한다. [복수귀 기물 등록부](../../crates/chesslayer/src/modes/avenger/content/pieces/mod.rs) · [공용 기물 정의](../../crates/chesslayer/src/content/pieces/mod.rs)

## 1. 완전한 정의 파일 만들기

아래는 대각선 두 칸을 뛰는 **새 기물 예시**다. 중간 칸은 검사하지 않고 도착 칸의 아군/적 여부를 공통 계산기가 판정한다. 아직 등록된 콘텐츠가 아니므로 2단계 등록을 함께 적용한다.

`modes/avenger/content/pieces/dancer.rs`의 예시다.

```rust
use super::{movement, PieceDefinition};
use crate::PieceType;

pub const DANCER: PieceType = 101;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    value: 30,
    description: "대각선 두 칸을 뛰어 이동·포획합니다. 중간 기물은 뛰어넘습니다.",
    ..PieceDefinition::new(DANCER, "dancer", "무희", movement)
};

fn movement() -> String {
    movement::steps(&[(-2, -2), (-2, 2), (2, -2), (2, 2)])
}
```

`101`은 예시다. 해당 모드 카탈로그에서 사용 가능한 종류 ID를 확인한다. 카탈로그마다 동일한 종류 ID와 키를 사용할 수 있다. 예를 들어 표준 룩의 행마를 재사용하면서 복수귀와 다른 강화 경로를 등록하려면 공용 `rook::DEFINITION`의 `upgrades`를 덮어쓴 정의를 해당 모드 카탈로그에 넣는다. 보드의 `Piece.id`는 배치할 때 따로 배정한다.

### 기본 속성

`PieceDefinition::new(kind, key, name, movement)`의 네 인자는 필수다.

| 속성 | 설명 |
| --- | --- |
| `kind: PieceType` | `u16` 숫자 종류 ID. 0은 예약하고, 이미 출시한 ID는 유지한다. |
| `key: &'static str` | 보드 카탈로그/DSL의 고유 이름. `piece(dancer)`, `transition(dancer)` 등이 참조하므로 단순한 영문 식별자를 권장 |
| `name: &'static str` | UI·기록의 한글 이름 |
| `movement: fn() -> String` | Chesssembly 소스를 반환. 각 전투 시작 때 파싱 |

다음은 필요한 경우에만 덮어쓴다.

| 선택 속성 | 기본값 | 설명 |
| --- | --- | --- |
| `value: i32` | `10` | AI 기물 가치 산정의 기본값 |
| `combat_profile: Option<(PieceClass, i32)>` | `None` | 카드가 참조하는 전투 분류와 점수. 비어 있으면 전투 엔진의 기본 분류와 점수를 사용한다. 예를 들어 `Some((PieceClass::Minor, 3))`은 표시 이름과 무관하게 경량 기물 점수 3을 지정한다. |
| `family: PieceFamily` | `Other` | 나이트·비숍 계열에 해당하면 정의에 분류를 지정한다. |
| `enemy_policy: Option<EnemyPolicy>` | `None` | 주 로얄로 배치됐을 때 사용할 AI 정책. 기본 탐색 예산은 전투 노드 등급을 따른다. |
| `enemy_intents: Option<IntentPolicy>` | `None` | 주 로얄로 배치됐을 때 사용할 행동 예고 정책. 비어 있으면 편성에 공통 기본값을 적용한다. |
| `description: &'static str` | `""` | 실제 능력 설명. 등록 시 반드시 작성하며 UI가 그대로 표시 |
| `upgrades: &'static [UpgradeDefinition]` | `&[]` | 휴식 강화 분기 목록. 각 항목은 대상 ID·이력 key·능력 변화·선행 조건 |
| `required_owned: &'static [PieceType]` | `&[]` | 복합 강화의 대상 정의에 필요한 선행 기물 종류를 나열한다. |
| `promotions: &'static [PieceType]` | `&[]` | 최종 랭크 승격 대상. 휴식 강화와 독립적인 목록 |
| `initial_double_step: bool` | `false` | 기존 폰 첫 두 칸 규칙 재사용. 일반 행마는 별도로 정의 |
| `royal`, `pawn`, `infantry_root`, `monster_only` | `false` | 각 기물이 해당 모드에서 맡는 역할. 보병 분류는 강화 경로를 따라 계승된다. |
| `can_act: bool` | `true` | 자체 이동·능력을 실행할 수 있는지 지정 |
| `capture_condition: CaptureCondition` | `Default` | 포획 판정을 기본 규칙 또는 읽기 전용 함수로 정의 |
| `layers`, `initial_layer` | `&[]`, `0` | 형태별 재정의 목록과 배치 시 초기 레이어 ID |

이미지는 `web/src/assets/pieces/<key>-white.svg`, `<key>-black.svg`로 등록한다. 공용 `PieceImage.tsx`가 Rust의 key·진영으로 이미지를 조회한다. 누락 파일은 오류 표식으로 표시하고 웹 자산 등록 테스트도 실패한다. `provenance.json`에 원본 경로·변경 내용·라이선스 확인 상태를 기록한다. [에셋 안내](../reference/ASSETS.md)

## 2. 등록하기 — 필수

`modes/avenger/content/pieces/mod.rs`에 모듈과 정의를 추가한다.

모듈은 기존 선언과 함께 둔다.

```rust
mod dancer;
pub use dancer::DANCER;
```

`ALL` 배열에는 해당 정의를 추가한다.

```rust
dancer::DEFINITION,
```

이후 복수귀의 기물 모듈에서 `DANCER`로 종류 ID를 참조한다. 전투는 각 정의의 `kind`로 프로그램을 조회한다. 한 카탈로그 안에서 종류 ID와 키는 고유해야 한다.

### 적 행동 예고 표

`IntentPolicy::Fixed`는 라운드별 `IntentSlot` 목록을 받는다. 일반 슬롯의 `boss_movement`는 `None`으로 둔다.

`IntentPolicy::Random`은 `crate::ai::intent::WeightedIntent` 목록을 받는다. 항목에 행동 종류, 가중치, 선택적인 조건 함수를 지정한다. 재사용 간격은 조건 함수에서 능력의 마지막 실행 라운드와 현재 라운드를 비교해 표현할 수 있다. [행동 예고 방식과 기본값](../architecture/AI_SEARCH.md#행동-예고)

## 3. 행마와 Chesssembly 연결

`Battle`은 선택된 `PieceCatalog`의 `key`로 보드 카탈로그를 만들고 기본 행마와 레이어별 `LayerMovement::Program`을 `Program::parse()`로 파싱한다. 턴 중 `Battle::battle_actions(from)`가 활성 레이어를 기준으로 행마와 등록된 능력의 합법 후보를 만든다. `Battle::apply_battle_action()`은 행동 수, 이동 이력, 가호, 지속 상태, 로얄 판정을 처리한다.

Chesssembly는 현재 보드에서 행마 후보를 만든다. 추기경의 무제한 분기 반사는 `cardinal.rs`의 `native_movement`가 같은 행마 자료형으로 후보를 만든다.

### 공통 조합 함수

`content/pieces/movement.rs`:

- `steps(directions)`: 각 방향의 `take-move(dx,dy)`를 `;`로 연결. 나이트, 킹처럼 지정한 변위 한 번의 이동/포획에 사용한다.
- `slides(directions)`: 각 방향의 `take-move(dx,dy) repeat(1)`. 빈 칸을 따라 반복하고 첫 적 포획에서 멈추며 아군을 통과하지 않는다.
- `DIAGONAL`, `ORTHOGONAL`, `KNIGHT`: 기존 방향 순서.
- `all_directions()`: 대각선 다음 직선 순서. 퀸·킹·아마존이 공유한다.

아마존의 정의는 `movement::slides(&movement::all_directions())`와 `movement::steps(movement::KNIGHT)`를 합친다. 퀸·나이트는 각 정의 파일에 방향 순서가 지정된 스크립트를 둔다. 같은 행마를 물려받는 강화는 기존 함수를 참조할 수 있다. 태풍 폰은 템페스트 폰의 행마를 참조하고 자신의 능력만 추가한다. 후보 순서는 동점 AI와 인덱스를 사용하는 명령 기록에 영향을 준다.

### 직접 DSL 반환

`movement()`는 다음처럼 기존 DSL을 그대로 반환할 수도 있다.

```rust
fn movement() -> String {
    "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1)".into()
}
```

각 체인은 원점에서 시작한다. 방향 `+1`인 플레이어의 `(dx,dy)`는 `(file + dx, rank - dy)`이며, 적은 두 축이 반전된다. 연쇄·분기와 행마식의 실행 조건은 [체섬블리 레퍼런스](../reference/CHESSEMBLY.md)를 따른다.

## 4. 실제 게임에 등장시키기

등록한 종류를 게임에 배치하려면 해당 공급처에 연결한다.

### 적 편성 — 선택한 전투에 출현시키려면

`modes/avenger/content/encounters/floorN/encounter_*.rs`에서 목표 전투의 `EncounterDefinition.placements`에 배치를 추가한다. 예를 들어 다음 항목은 c7에 예시 기물을 배치한다.

```rust
Placement::new(DANCER, 2, 1),
```

적 인스턴스 ID는 배치 목록 순서에 따라 100부터 할당한다. 기존 배치 순서와 ID를 유지하고 새 항목은 비어 있는 칸에 추가한다. 고정 로얄은 `royal_id`와 `additional_royal_ids`에 배치 ID로 지정한다. 신규 편성이면 해당 층 모듈과 `encounters::ENCOUNTERS`에 등록하고 원하는 원정 후보에 연결한다.

### 아군 시작 진형 — 필요할 때만

모드에 등록한 `starting_roster`가 원하는 종류와 시작 칸을 반환하도록 구성한다. 시작 진형이 영구 로스터의 ID와 부활 원점을 결정한다. 기존 부대의 진형 변경은 저장 복원에 영향을 준다. [부대 추가](adding-characters.md)

### 휴식 강화·다른 콘텐츠의 참조 — 필요할 때만

일반 폰의 템페스트·바운싱·도끼 보병·행렬 신도 분기는 `pawn.rs`의 `upgrades`에 정의한다. 템페스트 폰에서 태풍 폰, 바운싱 폰에서 완전탄성체로 이어지는 분기는 각 중간 기물 정의가 제공한다. `RestUpgrade { id, target }`, `rest_options`, `upgrade_paths`는 같은 정의를 읽는다. 복합 강화의 선행 종류는 대상 정의의 `required_owned`에서 읽는다. 최종 랭크 승격은 `promotions`에 별도로 등록한다. 카드나 진형이 요구하는 종류·분류는 각 효과의 조건을 따른다.

## 5. 특수 능력의 경계

- 기존 DSL로 표현 가능한 조건부 행마·제자리 포획·교환·종류 변환은 정의의 `movement()`에서 작성할 수 있다. 기존 액션 적용기가 실행한다.
- `initial_double_step: true`는 일반 폰/바운싱 폰의 첫 두 칸 규칙을 재사용한다. 이동한 적이 없고 플레이어 rank 6 / 적 rank 1일 때, 두 칸 모두 비어 있는 후보만 일반 후보 뒤에 붙인다. DSL은 `movement.rs`, 이동 이력 검사는 `Battle`이 담당한다.
- 가호·역습·로얄 보호는 종류별 행마가 아니라 공통 전투 규칙이다. 새 기물에도 기존 규칙이 적용된다.
- 행동 완료와 시체 포획 반응은 기물 정의의 `abilities`에 등록한다. `AbilityDefinition`에 ID, 시점, 조건, 대상, 횟수 제한과 효과 목록을 지정한다. 예를 들어 살육의 수레는 도살 수레의 자원 보상과 시체자루 획득을 순서대로 등록한다. 아군의 시체 포획을 관찰하는 능력은 `AfterAlliedCorpseCapture`를 쓴다. 같은 효과를 물려받는 강화형은 동일한 `AbilityId`와 정의를 참조할 수 있다.
- 직접 선택하는 능력은 `active_abilities`에서 후보 생성과 실행 동작을 연결한다. 사격 프로필을 쓰는 기물은 같은 정의에서 프로필을 선택한다. 살아 있는 기물이 제공하는 진영 규칙은 `passive_abilities`에 연결한다. 정찰병의 시작 보너스, 기수의 행마 주사위, 언덕의 왕의 승리 칸, 창고의 폭발에는 각각 `starting_bonuses`, `rolled_movement`, `movement_goal`, `on_defeat`가 있다. [전투 능력과 효과](../architecture/BATTLE_ENGINE.md)
- `transition(name)`은 등록된 `key`로 전투 보드의 종류를 변환한다. 최종 랭크 승격은 Battle이 `promotions`를 확인해 같은 효과를 붙인다. 로얄은 전투 중 인스턴스 ID로 추적한다. 다음 전투의 아군 로얄은 영구 `royal` 지정과 로얄 종류 정의로 확인한다.
- 로얄 포획과 승패는 전투 엔진에서 판정한다. 캐슬링과 앙파상 카드는 전투 엔진의 능력 경로를 사용한다. [카드 정의와 효과](adding-cards.md)

### 레이어와 포획조건

형태가 바뀌는 기물은 `PieceDefinition.layers`에 필요한 재정의만 추가한다. `PieceLayer::new(id)`에서 생략한 `image_key`, `name`, `description`, `movement`, `can_act`와 `capture_condition`은 기물 정의의 값을 사용한다. `initial_layer`는 기물을 배치할 때 사용하며 기본 레이어 0도 필요에 따라 명시적으로 정의할 수 있다. 행마 재정의는 `LayerMovement::Program(행마_함수)` 또는 `LayerMovement::Native(후보_함수)`를 사용한다.

기물 정의나 레이어의 `CaptureCondition::Custom(fn(&CaptureContext<'_>) -> bool)`에서 피격자·활성 레이어·최종 체력·원인과 관련 상태를 읽어 판정한다. `Default`는 유효 체력이 0 이하이거나 시체화될 때 포획으로 본다. 효과에서 형태를 바꿀 때는 `Battle::transition_piece_layer(at, layer)`를 호출한다. 전환 시 `PieceLayer.starting_stats`를 만나면 체력과 공격력을 적용하며 최초 배치에는 기물 정의의 `starting_stats`를 우선한다.

신성 불사조의 레이어 0은 기존 행마와 이미지를 상속하고, 체력이 소진되면 `on_defeat`에서 레이어 1로 전환한다. 레이어 1은 `divine_egg` 이미지, 이동 불가 행마, 기본 포획조건과 적 턴 종료 반응을 등록한다. 부화할 때는 같은 API로 레이어 0에 복귀한다. 두 형태가 같은 인스턴스 ID와 종류를 사용한다. 기존 `divine_egg` 종류는 이전 편성과 도감에서 읽을 수 있다. [신성 불사조 정의](../../crates/chesslayer/src/modes/avenger/content/pieces/nova_phoenix.rs) · [레이어와 포획 처리](../architecture/BATTLE_ENGINE.md#기물-레이어와-확정-포획)

## 6. 확인하기

등록된 기물 ID·키, DSL 파싱, 도감·강화 그래프 연결은 `cargo test -p chesslayer --test content`로 확인한다. 행마를 변경했다면 `new_movements`, `variants`, `composite_pieces` 중 해당 통합 테스트를 실행한다. Chesssembly 문법이나 계산기를 변경한 경우 `cargo test -p chessembly`도 실행한다.

새 행마는 시뮬레이터 또는 기물 테스트장에서 양쪽 진영의 경계·차단·포획을 확인한다. 이미지 변경은 해당 화면에서 확인하고, 자산 등록 방식을 수정했으면 `npm run test:e2e --prefix web -- tests/content-art.spec.ts`로 양측 키의 실제 자산 연결을 검사한다. [작업별 검증과 WASM 준비](../development/TESTING.md)
