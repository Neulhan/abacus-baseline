#!/usr/bin/env bash
# 사용법: run.sh <실행 파일 절대 경로> <항목들이 든 폴더 절대 경로>
# 항목 폴더마다 임시 폴더에 복사한 뒤 그 안에서 cmd 를 10초 제한으로 돌리고,
# 표준 출력·표준 오류·종료 코드를 expected.* 와 바이트 단위로 비교한다.
# 항목 폴더에는 아무것도 쓰지 않는다. 마지막 줄: "PASS n/m"

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <abs path to executable> <abs path to items dir>" >&2
  echo "PASS 0/0"
  exit 2
fi
ABACUS=$1
DIR=$2
case $ABACUS in /*) ;; *) echo "executable path must be absolute" >&2; echo "PASS 0/0"; exit 2 ;; esac
case $DIR in /*) ;; *) echo "items dir path must be absolute" >&2; echo "PASS 0/0"; exit 2 ;; esac
[ -d "$DIR" ] || { echo "no such dir: $DIR" >&2; echo "PASS 0/0"; exit 2; }

TMP=$(mktemp -d) || exit 2
trap 'rm -rf "$TMP"' EXIT

pass=0
total=0
for item in "$DIR"/*/; do
  item=${item%/}
  [ -f "$item/cmd" ] || continue
  name=${item##*/}
  total=$((total + 1))
  work=$TMP/w
  out=$TMP/actual.out
  err=$TMP/actual.err
  code=$TMP/actual.code
  rm -rf "$work"
  mkdir -p "$work"
  cp -R "$item"/. "$work"/
  rm -f "$work"/expected.out "$work"/expected.err "$work"/expected.code
  ( cd "$work" && env -i PATH="$PATH" ABACUS="$ABACUS" TZ=UTC HOME="$work" \
      timeout 10 bash ./cmd >"$out" 2>"$err"; echo $? >"$code" )
  bad=
  cmp -s "$out" "$item/expected.out" || bad="$bad stdout"
  cmp -s "$err" "$item/expected.err" || bad="$bad stderr"
  cmp -s "$code" "$item/expected.code" || bad="$bad code"
  if [ -z "$bad" ]; then
    pass=$((pass + 1))
  else
    echo "FAIL $name:$bad"
  fi
done
echo "PASS $pass/$total"
[ "$pass" -eq "$total" ]
