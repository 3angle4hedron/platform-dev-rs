#!/bin/bash
# Builds the Rattle core and its Rust twin, then holds them to:
#   1. each binary's in-binary selftest (same names, must be identical);
#   2. the golden vectors in vectors/policy-v1.tsv (Rattle and twin both match expected exit + stdout);
#   3. a differential sweep over score fields and device-list texts, plus the oversize and
#      bad-UTF-8 stdin edges; Rattle stdout/exit must equal the twin.
# Needs RATTLE_HOME for build.sh (defaults to the local toolchain under ~/.local/share).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
"$here/build.sh"
cargo build --release --offline --manifest-path "$here/twin/Cargo.toml" >/dev/null 2>&1
rb="$here/build/platform-dev-policy"
tb="$here/twin/target/release/platform-dev-policy-twin"
[ -x "$rb" ] || { echo "missing $rb"; exit 1; }
[ -x "$tb" ] || { echo "missing $tb"; exit 1; }

fail=0

# 1. selftest in both binaries
set +e
r_self=$("$rb" selftest)
r_self_code=$?
t_self=$("$tb" selftest)
t_self_code=$?
set -e
if [ "$r_self" != "$t_self" ]; then
  echo "FAIL selftest output differs between rattle and twin"
  diff <(printf '%s\n' "$r_self") <(printf '%s\n' "$t_self") || true
  fail=1
fi
if [ "$r_self_code" != "$t_self_code" ]; then
  echo "FAIL selftest exit differs: rattle=$r_self_code twin=$t_self_code"
  fail=1
fi
if ! grep -q " 0 failed, " <<<"$r_self"; then
  echo "FAIL rattle selftest reports failures"
  printf '%s\n' "$r_self"
  fail=1
fi
echo "selftest: $(tail -n1 <<<"$r_self") (rattle and twin identical)"

# 2. golden vectors: args<TAB>stdin<TAB>exit<TAB>stdout
golden_pass=0
golden_fail=0
while IFS=$'\t' read -r argsline stdin_col want_exit want_out; do
  [[ -z "${argsline:-}" || "$argsline" == \#* ]] && continue
  read -r -a av <<< "$argsline"
  if [ "$stdin_col" = "-" ]; then
    stdin_data=""
  else
    stdin_data="$stdin_col"
  fi
  exp=$(printf '%b' "$want_out")
  for pair in "rattle:$rb" "twin:$tb"; do
    name=${pair%%:*}
    bin=${pair#*:}
    set +e
    got=$(printf '%b' "$stdin_data" | "$bin" "${av[@]}" 2>&1)
    code=$?
    set -e
    if [ "$code" != "$want_exit" ] || [ "$got" != "$exp" ]; then
      echo "FAIL golden [$name] $argsline: exit=$code want=$want_exit out=$(printf '%q' "$got") want=$(printf '%q' "$exp")"
      fail=1
      golden_fail=$((golden_fail + 1))
    else
      golden_pass=$((golden_pass + 1))
    fi
  done
done < "$here/vectors/policy-v1.tsv"

# usage with no arguments
for pair in "rattle:$rb" "twin:$tb"; do
  name=${pair%%:*}
  bin=${pair#*:}
  set +e
  got=$("$bin" 2>&1)
  code=$?
  set -e
  if [ "$code" != "2" ] || [[ "$got" != usage:* ]]; then
    echo "FAIL no-args [$name]: exit=$code out=$(printf '%q' "$got")"
    fail=1
    golden_fail=$((golden_fail + 1))
  else
    golden_pass=$((golden_pass + 1))
  fi
done
echo "golden vectors: $golden_pass pass, $golden_fail fail"

# 3. differential sweep: rattle vs twin
diff_total=0
diff_fail=0
compare_pair() {
  local stdin_data="$1"
  shift
  local r_out t_out r_code t_code
  set +e
  r_out=$(printf '%b' "$stdin_data" | "$rb" "$@" 2>&1)
  r_code=$?
  t_out=$(printf '%b' "$stdin_data" | "$tb" "$@" 2>&1)
  t_code=$?
  set -e
  diff_total=$((diff_total + 1))
  if [ "$r_out" != "$t_out" ] || [ "$r_code" != "$t_code" ]; then
    echo "DIFF [stdin=$(printf '%q' "$stdin_data") $*]: rattle(exit $r_code)=$(printf '%q' "$r_out") twin(exit $t_code)=$(printf '%q' "$t_out")"
    fail=1
    diff_fail=$((diff_fail + 1))
  fi
}

# score sweep: every field combination of the scoring wrinkles
serials=("R5CY" "192.0.2.10:5555" "emulator-5554" "emulator-1:2" "A1" "" "x:y:z")
states=("device" "unauthorized" "offline" "recovery" "")
models=("-" "SM_S938W" "Quest_3S" "my_oculus" "VR" "vrs" "Q" "")
products=("-" "dm3q" "vr_head" "EUREKA")
devices=("-" "emu64xa" "quest")
for s in "${serials[@]}"; do
  for st in "${states[@]}"; do
    for m in "${models[@]}"; do
      for p in "${products[@]}"; do
        for d in "${devices[@]}"; do
          compare_pair "" score "$s" "$st" "$m" "$p" "$d"
        done
      done
    done
  done
done

# pick sweep: adb output texts built from device lines, every explicit-serial shape
header="List of devices attached\n"
lines=(
  "340YC device product:eureka model:Quest_3S device:eureka transport_id:1"
  "192.0.2.10:5555 device product:dm3q model:SM_S938W device:dm3q transport_id:2"
  "R5CY device product:dm3q model:SM_S938W device:dm3q transport_id:3"
  "emulator-5554 device product:sdk model:sdk device:emu transport_id:4"
  "R58M unauthorized transport_id:5"
  "A1 offline transport_id:6"
  "B2 device transport_id:7"
  "C3 device model:VR_HEAD"
  "* daemon started successfully"
  "stray"
  ""
)
texts=(
  ""
  "List of devices attached\n"
  "List of devices attached\nR5CY device\n"
  "List of devices attached\nR5CY device\nR5CY2 unauthorized\n"
  "List of devices attached\nR5CY device\r\nA1 unauthorized\r\n"
  "List of devices attached\nR5CY\tdevice\tmodel:SM_S938W\n"
  "List of devices attached\nR5CY device model:Quest_3S\nA1 device\n"
)
for a in "${lines[@]}"; do
  for b in "${lines[@]}"; do
    texts+=("$header$a\n$b\n")
  done
done
pick_serials=("" "R5CY" "340YC" "192.0.2.10:5555" "R58M" "missing" "A1")
for txt in "${texts[@]}"; do
  for s in "${pick_serials[@]}"; do
    if [ -z "$s" ]; then
      compare_pair "$txt" pick
    else
      compare_pair "$txt" pick "$s"
    fi
  done
done

# stdin edges: bad UTF-8, and one byte over the 1 MiB cap
compare_pair '\xff\xfe\n' pick
compare_pair "$(printf 'a%.0s' $(seq 1 1048577))" pick
compare_pair "$(printf 'a%.0s' $(seq 1 1048576))" pick
echo "differential sweep: $((diff_total - diff_fail)) pass, $diff_fail fail, $diff_total total"

if [ "$fail" -ne 0 ]; then
  echo "FAIL"
  exit 1
fi
echo "PASS: rattle binary and Rust twin agree"
