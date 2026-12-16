# abacus — 해커톤 스냅샷

`abacus` 는 텍스트 장부 파일을 읽어 잔액·거래 내역·가격 등을 보고하는 명령줄 복식부기 도구다. 이 저장소에는 C++ 원본(`src/`)과 사용 설명서(`doc/abacus3.texi`, `doc/abacus.1`)가 있고, 테스트는 없다.

## 과제

C++ 원본을 Rust 로 옮긴다.

- 결과물은 `rust/` 의 Cargo 프로젝트이고, `cargo build --release` 로 `abacus` 실행 파일이 나와야 한다.
- 명령줄 사용법(명령·옵션·환경 변수·설정 파일), 표준 출력·표준 오류의 글자, 종료 코드를 원본과 같게 맞춘다.
- 범위 밖: Python 연동(`src/py*`), GPG 암호화 지원.
- 채점은 원본과 같게 동작하는지 보는 비공개 테스트로 한다.

## 원본 빌드

Boost, GMP, MPFR, libedit 이 필요하다.

```sh
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build --target abacus -j
./build/abacus --version
```

## SoT

참가자가 만든 SoT 는 `sot/` 에 둔다. 형식은 자유다.
