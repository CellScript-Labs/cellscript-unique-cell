#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=${SOURCE_REPO:-$(cd "$lab/../.." && pwd)}
: "${CELLC:?set CELLC to the absolute path to cellc built at compiler.rev}"
case ${1:---archive} in
    --archive|--fresh) ;;
    *) echo 'usage: replay.sh [--archive|--fresh]' >&2; exit 2 ;;
esac
test "$(git -C "$repo/.deps/upstream" rev-parse HEAD)" = "$(cat "$repo/upstream.rev")"
test "$(git -C "$repo/.deps/ckb" rev-parse HEAD)" = "$(cat "$repo/node/ckb.rev")"
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/identity-source.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
git apply --unidiff-zero --whitespace=error-all "$lab/../producer/hooks.patch"
cp "$lab"/{producer.rs,result_replay.rs,accept.cell} node/src/
"$repo/scripts/study-deps.sh" "$repo"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/identity-build"}
RUN_DIR=$(mktemp -d "$repo/target/identity.XXXXXXXX")
export RUN_DIR
echo "Creation ID evidence at $RUN_DIR"
if [[ ${1:---archive} == --fresh ]]; then
    : "${CKB_BIN:?set CKB_BIN to the pinned local CKB integration binary}"
    cargo run --locked --manifest-path node/Cargo.toml -- --producer
else
    cp "$lab/signed.json" "$RUN_DIR/"
fi
cargo test --locked --manifest-path node/Cargo.toml -- receipts::notice_groups --exact --nocapture | tee "$RUN_DIR/vm.log"
grep -Fq 'test result: ok. 1 passed' "$RUN_DIR/vm.log"
cd "$RUN_DIR"
node "$lab/project.mjs"
if [[ ${1:---archive} == --archive ]]; then cmp rules.json "$lab/rules.json"; fi
