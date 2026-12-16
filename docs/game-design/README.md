# 게임 규칙과 콘텐츠 정의

이 디렉터리는 현재 브랜치의 구현과 콘텐츠 추가 절차를 다룬다. 과거 출시 시점의 규칙·임시 결정·검증 기록은 [아카이브](../archive/README.md)에 있다.

| 주제 | 현재 문서 |
| --- | --- |
| 기물과 테크트리 | [기물 등록, 행마, 테크트리와 승격](adding-pieces.md) |
| 영구 성장 | [영구 성장 시스템과 미확정 규칙](permanent-growth.md) |
| 유물과 상태 | [유물, 기물 상태이상과 칸 효과](relics-and-statuses.md) |
| 던전과 크로니클 | [던전 정의와 크로니클 추가 가이드](adding-dungeons.md) |
| 노드와 보상 | [노드 내용물과 보상 추가 가이드](nodes-and-rewards.md) |
| 원정 진행 | [지도와 층 진행](ACT_MAP.md), [몬스터 편성과 출현 경로](encounters.md) |
| 이벤트 | [원정 이벤트와 휴식](EVENTS.md) |
| 디버거 조우 | [부족의 독재자](final-boss.md) |

## 콘텐츠 추가 최소 수정 체크리스트

| 작업 | 최소 수정 범위 | 기본 계약 검증 |
| --- | --- | --- |
| **기물 + 테크트리 추가** | `content/pieces/<piece>.rs` 작성(`presentation` 포함) → `content/pieces/mod.rs` 등록 → [행마 비용표](../../crates/chesslayer/src/battle/movement_costs.rs)에 비용 등록 → `web/src/assets/pieces/<image_key>-{white,black}.svg` + `provenance.json` → `content/upgrades.rs`에 `UpgradeEdge` 추가 | `cargo test -p chesslayer --test content_contracts`, `cargo test -p chesslayer --test content` |
| **몬스터 + 조우 추가** | 신규 몬스터면 `content/pieces/<monster>.rs` 등록 + SVG → `content/encounters/<의미_있는_이름>.rs` 작성(`tier` 지정) → 대상 던전의 조우 목록(`content/dungeons/<dungeon>.rs`)에 연결 | `cargo test -p chesslayer --test content_contracts`, `cargo test -p chesslayer --test simulator` |
| **신규 기본 던전 추가** | `content/dungeons/<dungeon>.rs`에 `DungeonDefinition` 작성 → `content/dungeons/mod.rs`의 `BASIC_DUNGEONS`에 등록 | `cargo test -p chesslayer --test dungeons`, `cargo test -p chesslayer --test content_contracts`, `cargo test -p chesslayer --test act_map` |
| **새 이벤트 / 노드·보상 추가** | [이벤트 추가](EVENTS.md#새로운-이벤트-추가-방법) · [노드·보상 추가](nodes-and-rewards.md) 참고 | `cargo test -p chesslayer --test save_state`, `cargo test -p chesslayer-web` |

모든 기물은 [`content/pieces/`](../../crates/chesslayer/src/content/pieces/mod.rs) 전역 레지스트리에 1회 정의하며, 표시 메타데이터는 [`content/pieces/presentation.rs`](../../crates/chesslayer/src/content/pieces/presentation.rs)가 단일 진실 원천(SSOT)이다. 성장 연결도는 [`content/upgrades.rs`](../../crates/chesslayer/src/content/upgrades.rs)의 `UpgradeEdge`로 선언한다. 보드 구조·턴 규칙·고유 상태를 건드리는 예외 기믹만 [`battle/specials/`](../../crates/chesslayer/src/battle/specials/mod.rs)에 격리한다. `Battle`은 보드·행동 비용·상태이상·칸 효과·승패를, `Game`은 전투 진입·보상·영구 상태를 관리하며 실전·시뮬레이터·AI는 같은 전투 규칙을 사용한다. [콘텐츠 정의 모듈](../../crates/chesslayer/src/content/mod.rs) · [엔진 아키텍처](../architecture/ARCHITECTURE.md)

신규 콘텐츠는 기존 저장 타입과 등록부를 사용한다. 보존할 고유 상태가 생기면 해당 상태의 소유 모듈에서 내보내기·복원·검증을 구현하고 왕복 사례를 추가한다. 기존 정의의 저장 키, 보상 후보나 편성 순서처럼 복원과 이후 명령 결과에 영향을 주는 변경은 `ruleset_id`의 갱신 기준을 적용한다. 신규 콘텐츠에서 과거 명령 재생 호환성은 요구하지 않는다. [저장 계약](../architecture/SAVE_STATE_DESIGN.md#형식과-호환성-판정) · [왕복 테스트 정책](../development/TESTING.md#저장-변경의-왕복-검증)
