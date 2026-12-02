---
name: game-ai
description: Chesslayer 게임 AI의 탐색과 포지션 평가, 몬스터·보스별 행동 정책, 행동 후보·확률 분기, Worker 연결을 분석하거나 변경할 때 사용한다.
---

# 게임 AI

- [AI 탐색](../../../docs/architecture/AI_SEARCH.md)에서 정책 선정, 후보 생성, 탐색 예산, 평가 함수와 보스 전용 경로를 확인한다. 편성 ID·진영·턴·고정 시드·문제 행동을 먼저 정한다.
- [AI 모듈](../../../crates/chesslayer/src/ai/)과 [적 턴 실행](../../../crates/chesslayer/src/game/enemy_turn.rs)을 따라 후보 생성, 평가, 선택, 실전 적용을 대조한다. 의도한 정책 차이와 합법 후보 누락을 구분한다.
- 가중치나 탐색 예산을 조정한다면 대표 위치에서 이전 선택과 처리 시간을 비교한다. 확률 분기와 난수 고정은 AI 복제 상태에서 추적하고 실전 소비량을 확인한다.
- 실전과 AI가 같은 행동 규칙과 후처리를 지나도록 한다. Worker 변경은 요청과 추천이 같은 전투에서 적용되는지도 확인한다. [테스트 정책](../../../docs/development/TESTING.md)
