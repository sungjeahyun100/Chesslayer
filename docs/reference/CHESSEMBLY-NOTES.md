# 체섬블리 레퍼런스와 구현 대조

[기존 레퍼런스](CHESSEMBLY.md)의 문법과 예제는 원문을 보존했다. 아래는 `version/v1.0.0`의 `d60b57e`에서 확인한 문서 누락과 설명 차이다. 차이가 있는 동작의 의도와 레퍼런스 반영 여부는 별도로 결정한다.

## 레퍼런스와 코드의 차이

| 항목 | 현재 구현 | 근거 |
| --- | --- | --- |
| `free-wall-piece(key)`와 `barrier` | 체인에 `wall-piece`와 별도로 아군 기물 키 하나를 설정한다. `barrier`는 보드·마스크 경계와 두 설정에 일치하는 아군 기물을 벽으로 판정한다. `free-wall-piece`에 해당하는 아군 기물을 만나면 `barrier`를 실행한 프레임의 `free_move`를 켠다. 이후 그 프레임과 자식 프레임에서 만든 후보에 표시가 전달되며, 앞선 후보와 부모 프레임의 값은 그대로다. | [파서와 실행기](../../crates/chessembly/src/lib.rs) |
| `DefaultAction`의 필드 | `first`, `continuation` 외에 확인된 착지 경로 `route`와 `free_move`가 있다. 경로 정보는 `absolute` 계열, `anchor`, 성공한 `peek`, `read-anchor`에서 지워질 수 있다. `Catch`와 `Shift`는 경로 없이 후보를 만든다. 동등성 비교는 `first`, `continuation`을 기준으로 한다. | [실행기](../../crates/chessembly/src/lib.rs), [액션 타입](../../crates/chessembly/src/action.rs) |
| 거짓 조건에서 `{ ... }`와 `end` | `{`는 일반 식의 거짓 조건 처리보다 먼저 해석된다. 예를 들어 `false { move(-1,0) } true move(-1,0)`은 블록을 건너뛴 뒤 조건을 복구한다. 자식 블록에서 `end`에 도달할 때 조건이 거짓이면 닫는 괄호로 넘어가며 부모 프레임은 계속된다. | [실행기](../../crates/chessembly/src/lib.rs), [조건 테스트](../../crates/chessembly/tests/commands.rs) |
| `jump`의 포획 기억과 후보 교체 | `jump`는 현재 프레임의 포획 기억을 사용한다. 자식은 부모의 포획 기억을 복사하므로 `take(1,0) { jump(1,0) }`에도 적용된다. 교체할 단독 `Take`가 여러 개면 현재 체인에서 같은 포획 칸을 가리키는 첫 후보를 없애고 `TakeJump`를 결과 끝에 더한다. | [실행기](../../crates/chessembly/src/lib.rs) |
| `transition` 상태의 범위 | 설정을 바꾼 블록 밖에서도 현재 체인 안에서는 이후 후보에 적용된다. 다음 체인은 변환 설정 없이 시작한다. | [실행 문맥 초기화와 후보 생성](../../crates/chessembly/src/lib.rs) |

## 파싱과 실행을 검토할 때 확인할 항목

- 파서는 바깥 토큰 사이의 ASCII 공백을 건너뛴다. 인자 목록의 여는 괄호는 명령 이름 바로 뒤에서 인식한다. `{`, `}`, `;`와 인자 목록 끝의 `)`가 경계를 제공할 때 명령 사이의 공백을 생략할 수 있다. 예를 들어 `{move(-1,0)}move(0,1)`도 파싱된다. `#` 줄 주석은 인자 목록 밖에서 인식한다. [파서](../../crates/chessembly/src/lib.rs)
- 상대 좌표와 뒤집힌 절대 좌표의 계산에는 포화 산술을 사용한다. 실행 한도는 체인당 100만 명령이고, 프레임 한도는 최상위 프레임을 포함해 32개다. 조건이 참인 상태에서 32번째 자식 블록에 들어가면 `BlockLimit`이다. [실행기](../../crates/chessembly/src/lib.rs), [실행 한도 테스트](../../crates/chessembly/tests/behavior.rs)
- 파서는 체인마다 중괄호 짝과 `do`/`while` 짝을 연결하고 라벨의 정의 여부를 확인한다. `jmp`·`jne`·`repeat`의 목적지와 현재 블록의 프레임 범위가 같은지는 확인하지 않는다. 블록을 가로지르는 제어 흐름을 검토할 때는 후보 순서와 프레임 종료를 확인한다. [파서와 실행기](../../crates/chessembly/src/lib.rs)
- `Program::execute`의 결과는 후보 목록이다. 일반 액션 적용은 점유, 보드·마스크 범위, 효과별 좌표 관계 및 변환 키를 검사한다. 전투의 공개 이동 API는 현재 상태에서 합법 후보를 다시 구해 적용하므로 경로와 행마권 면제도 그 후보에서 읽는다. [액션 적용기](../../crates/chessembly/src/action.rs), [전투 이동 후보](../../crates/chesslayer/src/battle/movement.rs), [전투 적용기](../../crates/chesslayer/src/battle.rs)

## 고급 행마 예제의 현재 위치

[고급 행마 구현 기록](ADVANCED_MOVEMENT.md)의 나이트라이더, 유니콘, 구행, 텐쿠 예제는 현재 정의에서도 같은 방식으로 체인을 구성한다. [나이트라이더](../../crates/chesslayer/src/modes/avenger/content/pieces/knightrider.rs), [유니콘](../../crates/chesslayer/src/modes/avenger/content/pieces/unicorn.rs), [구행](../../crates/chesslayer/src/modes/avenger/content/pieces/hook.rs), [텐쿠](../../crates/chesslayer/src/modes/avenger/content/pieces/tengu.rs)

바운싱 나이트라이더의 접근과 반사 벡터는 기록과 같다. 현재 체인 시작부는 `wall-piece(bouncing_pawn) free-wall-piece(elastic_body)`를 사용한다. 추기경의 네이티브 행마도 완전탄성체를 반사벽으로 처리하며 방문 키에 `(칸, dx, dy, free_move)`를 사용한다. 전투에서는 완전탄성체에 반사한 경로로 이동하면 행마권을 소비하지 않는다. [바운싱 나이트라이더](../../crates/chesslayer/src/modes/avenger/content/pieces/bouncing_knightrider.rs), [복수귀 반사벽 설정](../../crates/chesslayer/src/modes/avenger/content/pieces/mod.rs), [추기경](../../crates/chesslayer/src/modes/avenger/content/pieces/cardinal.rs), [테스트의 행마권 사례](../../crates/chesslayer/tests/new_movements.rs)

## 관련 코드와 검증

- 파싱과 후보 평가의 시작점은 `Program::parse`와 `Program::execute`다. 보드와 카탈로그, 방향과 마스크는 `Board`에 있다. [실행기](../../crates/chessembly/src/lib.rs), [보드](../../crates/chessembly/src/board.rs)
- 전투는 기물 정의의 DSL을 파싱해 보관하고 후보를 구할 때 `Program::execute` 또는 해당 기물의 `native_movement`를 호출한다. [전투 초기화](../../crates/chesslayer/src/battle.rs), [행마 후보](../../crates/chesslayer/src/battle/movement.rs), [기물 정의](../../crates/chesslayer/src/content/pieces/mod.rs)
- 기존 검증은 식의 동작과 실패 조건, 후보 순서, 적용 후 보드, 전투에서의 행마권을 나눠 다룬다. 관련 소스가 바뀐 작업에서 영향 범위에 따라 실행할 대상을 고른다. [식 테스트](../../crates/chessembly/tests/commands.rs), [동작 테스트](../../crates/chessembly/tests/behavior.rs), [액션 스냅샷](../../crates/chessembly/tests/action_snapshots.rs), [고급 행마 테스트](../../crates/chesslayer/tests/new_movements.rs), [검증 정책](../development/TESTING.md)
