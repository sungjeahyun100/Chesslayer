---
name: chessembly
description: Chesslayer의 체섬블리 표현식과 행마 체인을 작성·추적·검토한다. 커스텀 기물, 반복과 분기, 포획·충돌·반사, 경로 미리보기 또는 파서와 실행기의 문서 차이를 다룰 때 사용한다.
---

# 체섬블리

- [문법 레퍼런스](../../../docs/reference/CHESSEMBLY.md)와 [구현 대조 노트](../../../docs/reference/CHESSEMBLY-NOTES.md)를 읽고 [기물 정의](../../../crates/chesslayer/src/content/pieces/)에서 실제 행마를 찾는다.
- 시작 칸·진영 방향·점유 상태를 정하고 체인별 좌표, 분기 프레임, 누적 액션과 실패 지점을 추적한다. 목적지 외에도 실제 포획, 경유 경로, 저장 좌표와 레지스터를 확인한다.
- 유사 기물의 식과 조합 함수를 활용한다. 최종 합법성, 승격, 능력으로 인한 제한은 [엔진 아키텍처](../../../docs/architecture/ARCHITECTURE.md)에서 게임 경계를 확인한다.
- 변경 시 양 진영, 빈 칸·아군 차단·적 포획·보드 경계 중 영향받는 대표 사례를 고른다. 원문과 실행이 다르면 식·재현 입력·실제 결과·근거를 기록한다. [테스트 정책](../../../docs/development/TESTING.md)
