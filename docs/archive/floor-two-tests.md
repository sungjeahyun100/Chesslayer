# 2층 구현 검증

> 아래 명령·기보·결과는 구현 당시의 기록이다. 현재 작업에 사용할 검증은 [테스트 정책](../development/TESTING.md)에서 선택한다.

`cargo test -p chesslayer --test encounters`는 2층 배치의 기물 수와 좌표, 무작위 로얄의 전투별 선택, 제왕의 포획 행마 흡수·선공권 상쇄, 쌍둥이 신의 두 로얄 포획과 첫 번째 포획 뒤 적 AI 진행을 확인한다. 기존 1층 배치와 구행 보스 동작도 같은 파일에서 회귀 확인한다.

`cargo test -p chesslayer --test act_map --test rewards`는 2층 노드의 등장 후보와 1층 보스 보상 뒤 층 전환, 2층 보스 보상 뒤 승리를 확인한다.

`cargo test --workspace`는 기존 전투·보상·유물 동작의 회귀를 확인한다. `npm run wasm --prefix web`로 브라우저 엔진을 갱신한 다음 `npm run build --prefix web`와 `npm run test:e2e --prefix web`로 이미지·지도 표시 및 브라우저 저장 재생을 확인한다.
