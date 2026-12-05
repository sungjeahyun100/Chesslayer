# 게임 규칙과 콘텐츠 정의

이 디렉터리는 현재 브랜치의 구현과 콘텐츠 추가 절차를 다룬다. 과거 출시 시점의 규칙·임시 결정·검증 기록은 [아카이브](../archive/README.md)에 있다.

| 주제 | 현재 문서 |
| --- | --- |
| 기물과 능력 | [기물 등록, 행마, 강화와 승격](adding-pieces.md) |
| 카드와 부대 | [카드 정의와 효과](adding-cards.md), [부대의 로스터, 덱과 보상 풀](adding-characters.md) |
| 유물과 상태 | [유물, 기물 상태이상과 칸 효과](relics-and-statuses.md) |
| 원정 진행 | [지도와 층 진행](ACT_MAP.md), [몬스터 편성과 출현 경로](encounters.md) |
| 이벤트 | [이벤트 규칙과 UI 계약](EVENTS.md) |
| 최종 결전 | [부족의 독재자](final-boss.md) |

콘텐츠 정의 모듈은 등록 ID, 표시 정보, 능력 구성, 등장 경로를 연결한다. `Battle`은 보드·행동 비용·상태이상·칸 효과·승패를, `Game`은 전투 진입·보상·영구 상태를 관리한다. 실전, 시뮬레이터, AI는 같은 전투 규칙을 사용한다. [콘텐츠 정의 모듈](../../crates/chesslayer/src/content/mod.rs) · [엔진 아키텍처](../architecture/ARCHITECTURE.md)

등록된 종류 ID, 명령 키, 보상 후보 순서와 편성 순서는 저장 재현에 영향을 줄 수 있다. 변경 전 등록과 저장 복원 경로를 확인한다. [테스트 정책](../development/TESTING.md)
