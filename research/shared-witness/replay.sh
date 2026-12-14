#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${CELLC:?supply the absolute path of cellc at compiler.rev}"
case ${1:---archive} in
    --archive|--fresh) ;;
    *) echo 'usage: replay.sh [--archive|--fresh]' >&2; exit 2 ;;
esac
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/witness-source.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/base.rev")" research/producer |tar -x -C "$stage"
cd "$stage"
git -C "$repo" archive "$(cat research/producer/source.rev)" |tar -x -C "$stage"
git apply --unidiff-zero --whitespace=error-all research/producer/hooks.patch
git apply --unidiff-zero --whitespace=error-all "$lab/experiment.patch"
cp research/producer/{producer,result_replay}.rs "$lab"/{accept.cell.in,notice.cell} node/src/
"$repo/scripts/study-deps.sh" "$repo"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/witness-build"}
RUN_DIR=$(mktemp -d "$repo/target/witness.XXXXXXXX")
export RUN_DIR
echo "Signed witness evidence at $RUN_DIR"
if [[ ${1:---archive} == --fresh ]]; then
    : "${CKB_BIN:?supply the pinned integration binary}"
    cargo run --locked --manifest-path node/Cargo.toml -- --producer
else
    cp "$lab/signed.json" "$RUN_DIR/"
fi
cargo test --locked --manifest-path node/Cargo.toml -- receipts::notice_groups --exact --nocapture | tee "$RUN_DIR/vm.log"
grep -Fq 'test result: ok. 1 passed' "$RUN_DIR/vm.log"
cd "$RUN_DIR"
node "$stage/research/producer/project.mjs"
if [[ ${1:---archive} == --archive ]]; then cmp rules.json "$lab/rules.json"; fi
