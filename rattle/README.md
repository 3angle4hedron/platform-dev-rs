# Rattle core — phone device selection

`core/src/agent_policy.rt` is platform-dev's pure device-selection decision core in Rattle's
Rust dialect: parse `adb devices -l` output, score a device for default selection (usable
phones over headsets, USB over network/emulator), and pick the requested serial or the best
usable phone (last on ties, like Rust `Iterator::max_by_key`). Seeds: `src/android.rs`
`parse_devices` and `src/phone.rs` `device_score` / `pick_device`.

- `core/src/agent_policy.rt` — the pure decisions.
- `core/src/main.rt` — CLI: `pick [SERIAL]` (adb text on stdin), `score SERIAL STATE MODEL
  PRODUCT DEVICE` (`-` = absent field), `selftest`.
- `twin/` — pure-Rust twin (`platform-dev-policy-twin`) that calls the crate's own
  `parse_devices` / `device_score` / `pick_device`, same CLI, output and exit codes.
- `vectors/policy-v1.tsv` — golden rows: `args<TAB>stdin<TAB>exit<TAB>stdout` (`-` = no
  stdin, `\n` escapes).
- `build.sh` — `rattle build --unproved` -> `build/platform-dev-policy` (static x86-64 Linux).
- `check.sh` — builds both, runs each selftest, checks every golden vector against both, then
  diffs Rattle vs twin over the score field sweep, the device-list pick sweep, bad UTF-8 and
  one byte over the 1 MiB stdin cap.

## Build and test

    bash rattle/build.sh
    bash rattle/check.sh

`build.sh` defaults `RATTLE_HOME` to
`~/.local/share/rattle-toolchain/rattle-main/rattle` (override with `RATTLE_HOME=...`).

Last measured run (2026-12-20):

    selftest: vectors: 19 passed, 0 failed, 19 total (rattle and twin identical)
    golden vectors: 70 pass, 0 fail
    differential sweep: 4259 pass, 0 fail, 4259 total
    PASS: rattle binary and Rust twin agree

`build/platform-dev-policy`: static-pie x86-64 Linux ELF. The build is `--unproved`: Rattle
checks the program, no functional-correctness theorem is claimed.

## The spec (pinned by vectors)

`parse_devices(text)` mirrors `adb devices -l`: skip blank lines, `List of devices...` and
`*` lines; the first two whitespace tokens are serial and state (fewer than two -> skip the
line); each remaining `key:value` token fills `model`, `product`, `device`, `transport_id`;
other keys are ignored.

`device_score(device)`:

1. `state != "device"` -> -100
2. serial contains `:` -> -5
3. serial starts with `emulator-` -> -10
4. label = `model product device` (absent = empty), ASCII lowercased; contains any of
   `quest`, `oculus`, `vr` -> -2 (once)

`pick_device(devices, serial)`: a non-empty explicit serial returns the first matching
device whatever its state, or `NONE`; otherwise the highest-scoring device with state
`device`, the last one on ties, or `NONE` when no device is usable.

Mutation hand-checked against this core (made a test fail, then reverted): tie-break
`>=` -> `>` in `pick_device` — caught by the selftest (`pick tie takes the last`), two
golden vectors and the differential sweep.
