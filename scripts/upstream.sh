#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."

# The original Loader reads ../build/<CAPSULE_TEST_ENV>/unique-type from tests/.
# A separate archive keeps both build slots out of the reference checkout.
stage=$(mktemp -d "$PWD/target/upstream.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C .deps/upstream archive "$(cat upstream.rev)" Cargo.toml Cargo.lock contracts tests LICENSE | tar -xf - -C "$stage"
mkdir -p "$stage"/build/{release,debug}
cp target/reference/unique-type "$stage/build/release/unique-type"
cp target/artifacts/unique.elf "$stage/build/debug/unique-type"
export CARGO_TARGET_DIR="$PWD/target/upstream-host"
for slot in release debug; do
  log="$PWD/target/upstream-$slot.log"
  CAPSULE_TEST_ENV="$slot" cargo +1.97.1 test --locked --manifest-path "$stage/Cargo.toml" -p tests --lib -- --test-threads=1 | tee "$log"
  grep -Fq 'test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out' "$log"
  grep '^test tests::' "$log" | LC_ALL=C sort > "target/upstream-$slot.txt"
  cmp docs/upstream.txt "target/upstream-$slot.txt"
done
