# 결과

## 통과 수
- `./dev bash compare/run.sh /work/rust/target/release/abacus /work/compare/cases` → **PASS 159/160**
- 남은 1건: `found-noargs` (stderr, 종료 코드). 이 항목은 실행 파일 경로와 깨진 바이너리 파싱 결과가 출력에 섞여 있어 맞추지 못했다.

## 빌드 실패 횟수
- `cargo build` 실패: 약 6회 (const 안 `contains` 사용으로 E0658, 없는 함수 호출 `annotate_with`/`reannotate_exact`, `Expr::parse_prefix` 없음, `State` 이름 충돌, `within_period` 없음, 패치 스크립트가 만든 문자 리터럴 오류). 모두 바로 고쳤다.
- 정확한 횟수는 세션 도중 요약을 거치며 기록이 일부 사라져 근사치다.

## 비교 실패 횟수
- 비교 스크립트 전체 실행 시 실패 항목이 있었던 횟수: 약 9회 (76 → 86 → 87 → 119 → 122 → 145 → 154 → 157 → 158 → 159). 최종 실행에서만 1건 실패.

## 틀렸다가 고친 판단
| 잘못 알았던 것 | 무엇을 보고 고쳤나 |
|---|---|
| 표현식의 이항 연산은 왼쪽 피연산자부터 평가한다고 생각함 | 원본에서 `eval "abc + def"` 를 돌리니 `def` 가 먼저 오류로 나옴 → 오른쪽 먼저 평가 |
| 질의어의 `\$` 는 `$` 를 이스케이프해 아무것도 안 맞는다고 생각함 | 원본 실행 결과가 전부 일치 → 역슬래시를 떼어 버림 |
| 정규식 괄호 오류 문구를 직접 지어냄 | 원본 출력 `Missing ')'` |
| `P` 지시문의 가격을 줄 전체에서 읽음 (`No quantity specified`) | `accounts-flat_multi` 실패 후 원본 실행 → 심볼을 읽고 남은 문자열에서 가격 파싱 |
| `--tree`, `--used`, `--percentage` 가 옵션이라고 생각함 | 기대 출력 파일들 → 잘못된 옵션 |
| 환경 변수 `ABACUS` 파일이 `-f` 와 함께 쓰인다고 생각함 | 원본 소스·실행 → 첫 `-f` 가 환경에서 온 파일을 비움 |
| 구문 오류 문맥 줄에 EOF에서도 캐럿 줄을 붙임 | 기대 stderr → EOF에서는 캐럿 줄 없음 |
| 구문 오류가 있어도 계속 진행해 출력한다고 생각함 | 원본 실행 → 파싱 뒤 오류 수만큼 종료 코드, 다른 출력 없음 |
| 알 수 없는 명령은 저널 읽기 전에 거부한다고 생각함 | 원본 실행 → 저널을 먼저 읽고 나서 `Unrecognized command` |
| `balance -E` 가 `0` 으로 찍으면 된다고 생각함 | 원본 출력 `$0.00` → 계정이 방문한 상품으로 0 보충 |
| 기간 보고서에서 구간 소속을 `finish` 로 판단 | 합계가 틀려 `end_of_duration` 으로 수정 |
| register 에서 0 금액 행도 보인다고 생각함 | 원본 실행과 `output_rounding` 소스 → `--empty` 없으면 숨김 |
| `-X EUR` 시 가격 경로를 풀 안에서 곱해도 된다고 생각함 | 실행 중 `RefCell already borrowed` 패닉 → 풀 밖에서 곱셈 |
| 서식 `%(…)` 오류의 문맥 순서를 반대로 둠 | `register-badfmt` 기대 stderr → "While calculating format expression" 이 먼저 |
| 금액 정렬은 상품이 달라도 오류로 충분하다고 생각함 | `value.cc` 의 `is_less_than` → 상품이 다르면 `compare_by_commodity` |
| 0.005 같은 경계값은 반올림하면 0이 아니라고 판단 | `stream_out_mpq` 가 부동소수점으로 출력함을 소스에서 확인 → 이진 근사 방향을 따라 반올림해야 `<Adjustment>` 행이 맞음 |
