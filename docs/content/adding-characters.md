# 부대 추가

부대의 등록 단위는 `crates/chesslayer/src/content/characters/<id>.rs`의 `SQUAD: SquadDefinition`이다. 현재 복수귀의 정의는 `avenger.rs`에 있다.

1. `DEFINITION: Character`에 ID·이름·설명·시작 유물·해금 층을 지정한다. 시작 유물의 효과는 `content/relics.rs`에 등록한다.
2. `SQUAD: SquadDefinition`의 `formation`에 후열 8칸의 종류와 선택적 전열 종류를 지정한다. `None`이면 표준 16기 진형을 쓴다. 영구 로스터는 이 진형에서 기물 ID와 원점을 받는다.
3. `starting_deck`에 시작 카드 종류를 인스턴스 ID 발급 순서로 나열한다. `card_pool`과 `relic_pool`은 원정 보상과 상점에서 사용한다. [카드 추가](adding-cards.md)
4. `turn_rule`에 기존 `Standard` 또는 `FreshFive`를 지정한다. 현재 `resource`는 `ResourceRule::Mana`를 사용한다. `card_movement`는 카드 기반 행마권을 켠다.
5. `characters/mod.rs`에 모듈을 선언하고 `ALL`과 `SQUADS`에 등록한다. `ALL`은 웹 선택 화면의 표시 순서를, `SQUADS`는 부대 ID의 원정 초기화와 보상 풀을 결정한다.

기존 부대의 문자열 ID, 시작 덱·진형 순서, 보상 후보 순서와 난수 소비 시점은 명령 기반 복원에 영향을 준다. 등록은 `cargo test -p chesslayer --test content`로, 저장 재생에 영향을 주는 변경은 `cargo test -p chesslayer-web --lib save_tests`로 확인한다. [테스트 정책](../TESTING.md)
