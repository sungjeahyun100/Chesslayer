# 기물 진영 독립성 조사

## 조사 범위

전역 레지스트리 111종을 조사했다. 일반 등록 100종과 모노피스 등록 11종을 포함한다. 신성 불사조의 알 레이어도 확인했다. 독립 등록된 신성의 알은 목록에 따로 포함된다. 시체는 양쪽에서 포획할 수 있는 중립 기물이다. [전역 기물 레지스트리](../../crates/chesslayer/src/content/pieces/mod.rs)

### 기본 및 변형 (42종)

폰 (`pawn`) · 나이트 (`knight`) · 비숍 (`bishop`) · 룩 (`rook`) · 퀸 (`queen`) · 킹 (`king`) · 레이싱 킹 (`racing_king`) · 도박꾼 (`gambler`) · 기수가 된 경마사 (`jockey`) · 언덕의 왕 (`hill_king`) · 로열나이트 (`royal_knight`) · 더블 킹 (`double_king`) · 트리플 킹 (`triple_king`) · 태풍 킹 (`typhoon_king`) · 아마존 (`amazon`) · 템페스트 폰 (`tempest_pawn`) · 템페스트 룩 (`tempest_rook`) · 템페스트 비숍 (`tempest_bishop`) · 템페스트 나이트 (`tempest_knight`) · 템페스트 퀸 (`tempest_queen`) · 바운싱 폰 (`bouncing_pawn`) · 바운싱 룩 (`bouncing_rook`) · 바운싱 비숍 (`bouncing_bishop`) · 바운싱 퀸 (`bouncing_queen`) · 구행 (`hook`) · 나이트라이더 (`knightrider`) · 유니콘 (`unicorn`) · 바운싱 나이트라이더 (`bouncing_knightrider`) · 텐쿠(天狗) (`tengu`) · 추기경 (`cardinal`) · 행마의 신 (`movement_god`) · 바운싱 템페스트 퀸 (`bouncing_tempest_queen`) · 바운싱 템페스트 룩 (`bouncing_tempest_rook`) · 바운싱 템페스트 비숍 (`bouncing_tempest_bishop`) · 태풍 퀸 (`typhoon_queen`) · 태풍 룩 (`typhoon_rook`) · 태풍 비숍 (`typhoon_bishop`) · 태풍 나이트 (`typhoon_knight`) · 제왕 (`emperor`) · 켄타우로스 (`centaur`) · 랍스타 (`lobster`) · 템페스트 킹 (`tempest_king`).

### 보병과 선봉대 (9종)

도끼로 무장된 보병 (`axe_infantry`) · 장창으로 무장된 보병 (`spear_infantry`) · 검으로 무장한 보병 (`sword_infantry`) · 장창과 도끼로 무장된 보병 (`halberd_infantry`) · 권총과 냉병기로 무장된 보병 (`pistol_infantry`) · 선봉 부대장 (`vanguard_officer`) · 말을 탄 선봉 부대장 (`mounted_officer`) · 선봉대장 (`vanguard_commander`) · 말을 탄 선봉대장 (`mounted_commander`).

### 연회 계열과 시체 (25종)

웃는 왕 (`smiling_king`) · 축배의 군주 (`toast_lord`) · 환희의 군주 (`ecstatic_lord`) · 가면의 귀부인 (`masked_lady`) · 붉은 귀부인 (`red_lady`) · 만찬의 귀부인 (`banquet_lady`) · 초대의 귀부인 (`inviting_lady`) · 도살 수레 (`butcher_cart`) · 운구 수레 (`funeral_cart`) · 살육의 수레 (`slaughter_cart`) · 연회의 수레 (`feast_cart`) · 도취의 사제 (`intoxicated_priest`) · 향연의 사제 (`feast_priest`) · 황충의 대사제 (`locust_high_priest`) · 허기의 사제 (`hunger_priest`) · 광란의 무희 (`frenzied_dancer`) · 가면의 무희 (`masked_dancer`) · 환희의 무희 (`ecstatic_dancer`) · 유혹의 무희 (`tempting_dancer`) · 행렬의 신도 (`procession_follower`) · 굶주린 신도 (`hungry_follower`) · 탐식의 신도 (`glutton_follower`) · 초대의 신도 (`inviting_follower`) · 시체 (`corpse`) · 영원한 주빈 (`eternal_guest`).

### 포병과 드론 (12종)

창고 (`warehouse`) · 소총수 (`rifleman`) · 박격포병 (`mortar`) · 수류탄 드론 (`drone`) · C4 드론 (`c4_drone`) · 기관총 드론 (`machine_gun_drone`) · 전술핵 드론 (`tactical_nuke_drone`) · 유탄발사기 드론 (`grenade_launcher_drone`) · 전차 (`tank`) · 고폭탄 전차 (`he_tank`) · 열화우라늄날개안정분리철갑탄 전차 (`ap_tank`) · 쌍열포 (`double_barrel`).

### 특전대 (9종)

파편 첨가물 (`fragment_tank`) · 돌격 특전대원 (`commando`) · 정예 특전대원 (`elite_commando`) · 정찰병 (`scout`) · 유령 정찰병 (`phantom_scout`) · 저격수 (`sniper`) · 명사수 (`marksman`) · 특수부대 지휘관 (`special_commander`) · 그림자 지휘관 (`shadow_commander`).

### 기타 전역 등록 (3종)

부족의 독재자 (`tribal_dictator`) · 태풍 폰 (`typhoon_pawn`) · 완전탄성체 (`elastic_body`).

### 모노피스 등록 (11종)

킬러 퀸 (`killer_queen`) · 신성 불사조 (`nova_phoenix`) · 신성의 알 (`divine_egg`) · 순간이동자 (`teleporter`) · 유령 임산부 (`pregnant_ghost`) · 혈귀 (`vampire`) · 은신비숍 (`stealth_bishop`) · 태풍 (`typhoon`) · 4차원 게릴라 (`dimensional_guerrilla`) · 더 월드 (`the_world`) · 더 핸드 (`the_hand`).

## 발견하고 수정한 규칙

| 발견 | 수정 |
| --- | --- |
| 더 월드는 적만 시전할 수 있었고 플레이어의 행동·카드·재사용 제한을 고정했다. | 시전자 상대의 다음 세 턴을 정지한다. 상대가 정상 턴을 한 번 마치면 재사용할 수 있다. 정지된 진영과 재사용 제한을 저장하고 AI는 정지된 턴을 넘긴다. 카드 부대가 정지되면 손패가 보존된다. |
| 4차원 게릴라의 AI 예측은 플레이어 턴을 고정해서 넘겼고, 외곽 붕괴의 동률 귀환은 절대 좌표를 사용했다. | AI 예측은 실제 시전자와 턴 전이를 사용한다. 양 진영이 시전하고 두 후속 턴에 외곽을 이용한다. 귀환은 시전자 방향에 맞춰 결정한다. 기존 적 게릴라의 동률 순서를 유지한다. |
| 제왕의 행마 흡수는 적이 포획할 때만 적용됐고 선공권은 적 조우에서만 설정됐다. | 상대를 직접 포획한 제왕에 흡수 상태를 기록한다. 전투 시작 선공권을 보유 진영에 주며 양측에 선공권이 있으면 상쇄한다. |
| 선봉대장 계열의 이중 지휘는 적 행동 예산만 변경했다. | 가진 진영의 기본 행동 횟수에 반영한다. 행마권과 마나를 쓰는 부대는 해당 부대의 자원 규칙을 적용한다. |
| 독재자의 HP·탄창·갈고리·행동 슬롯은 주 적 로얄 한 기에 고정됐다. 플레이어 명령에 습득 능력의 종류를 전달할 필드도 없었다. | 상태를 기물 ID별로 관리하고 갈고리는 해당 기물의 턴 시작에 처리한다. 습득 행마와 능력을 양측의 공용 후보와 실제 실행에 연결했다. 최종 결전은 지정된 적 보스의 예고와 슬롯을 사용한다. |
| 은신비숍은 플레이어 관측 화면을 기준으로만 평가했다. 불사조의 로얄 목표 잠금과 일부 설명도 적 전용 전제를 사용했다. | 은신 시야는 관측 진영 기준이며 AI는 숨은 기물을 직접 지정하는 능력을 후보에서 피한다. 불사조의 목표 잠금은 편성에서 지정한 로얄에 적용하고, 부화는 소유 진영 턴을 센다. |
| 일부 행마·사격 방향과 설명이 진영 번호에 직접 결합됐다. | 폰의 첫 두 칸·승격 랭크 및 전방 사격은 보드의 소유자 방향을 사용한다. 시전·지속시간과 창고 파괴 설명을 상대 진영 및 포병대 규칙에 맞춰 고쳤다. |

## 진영을 기준으로 유지한 규칙

- 부대의 행마권, 영웅 부대 마나 비용, 카드 드로우와 손패, 공유 탄약은 플레이어의 부대 자원이다. 독재자의 탄창은 각 기물 소유다. 양쪽 창고는 같은 폭발을 일으키며 포병대의 탄약 수급과 목표는 편성·부대에 연결된다.
- 황충의 축복과 영원한 만찬의 마나·추가 행마 보상은 기존 부대 자원과 적 행동 예산을 따른다. 후속 표적 효과는 같은 후보 조건을 사용하며 플레이어는 입력으로, AI는 정해진 우선순위로 대상자를 고른다.
- 출현 가중치와 예고, 시작 진형, 원정 로스터 동기화와 영구 부활, 카드·유물, 조우별 로얄 배치와 레이싱 목표, 전투 보상은 각 소유 규칙에 둔다.

## 구조적 제약

- 로스터의 주 로얄과 조우의 주·추가 로얄은 별도 구조다. 조우 기본 목표와 플레이어 로스터의 영구 저장 계약도 별도로 유지한다.
- 은신은 관측 정보와 직접 표적 선택에 적용한다. AI의 판정 투영과 평가에는 여전히 실제 보드가 쓰이므로 완전한 불완전정보 탐색까지 제공하지 않는다.
- 시간정지와 아공간은 각각 전장에 하나만 유지되는 효과다. 고유 상태의 저장에 `schema_version = 3`과 `ruleset_id = "chesslayer-r7"`을 적용했다. 기존 호환성 절차가 이전 슬롯 원본과 별도 계정 진행도를 보존한다. [저장 계약](../roadmap/SAVE_STATE_DESIGN.md#형식과-호환성-판정)

## 회귀 테스트 위치

- 등록부 전체의 반전 배치, 능력 후보와 실행 결과, 더 월드·게릴라·독재자·불사조의 저장 왕복을 검사한다. [공통 진영 테스트](../../crates/chesslayer/src/battle/faction_tests.rs)
- 영웅 진영의 더 월드와 게릴라를 실제 원정 명령으로 조작하고 기존 적 조우의 행동과 카드 처리를 검사한다. [원정 회귀 테스트](../../crates/chesslayer/tests/timed_monsters.rs)

## 검증 결과

- `cargo test --workspace --offline --lib --tests`에서 라이브러리와 통합 테스트 377개가 통과했다. 예제까지 포함한 명령은 기존 `expansion_balance`의 비공개 `Battle::royal_id` 필드 접근으로 컴파일이 중단됐다.
- Playwright의 모노피스·최종 보스·영웅·부대 기능·원정 디버거 회귀 테스트 29개가 통과했다.
- WASM과 웹 프로덕션 빌드가 통과했다. 최종 WASM의 게릴라·시간정지·킬러 퀸 집중 회귀 테스트 4개가 통과했다.
