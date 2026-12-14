#!/usr/bin/env bash
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${COMPILER_REPO:?provide the absolute CellScript repository path}"
: "${CELLC:?provide the absolute path to cellc built from compiler.rev}"
case "${1:-}" in
    --fresh) : "${CKB_BIN:?build the node at node/ckb.rev}" ;;
    '') (cd "$lab" && sha256sum --check receipts.sha256) ;;
    *) echo 'usage: signed.sh [--fresh]' >&2; exit 2 ;;
esac
stage=$(mktemp -d "${TMPDIR:-/tmp}/signed-args.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
source_rev=$(git -C "$repo" show "$(cat "$lab/driver.rev"):research/authoring-v16/signed/source.rev")
git -C "$repo" archive "$source_rev" | tar -xf - -C "$stage"
cd "$stage"
"$repo/scripts/study-deps.sh" "$repo"
test "$(git -C .deps/cellscript rev-parse HEAD)" = "$(cat compiler.rev)"
test -z "$(git -C .deps/cellscript status --porcelain)"
mkdir -p target/program/src
(
    cd target/program
    cp "$lab/checked.cell" src/main.cell
    git -C "$COMPILER_REPO" show "$(cat "$lab/compiler.rev"):examples/checked-bytes/checked.cell" > src/checked.cell
    "$CELLC" ./src/main.cell --entry-action verify --target riscv64-elf --target-profile ckb \
        --artifact-assurance independent -o checked.elf
    "$CELLC" verify-artifact checked.elf --verify-sources --deny-fail-closed --expect-target-profile ckb
)
args=()
mkdir -p target/reference
git -C .deps/upstream show "$(cat upstream.rev):deloyments/mainnet/deloyments/2024-04-03-info.json" > target/deployment.json
node -e 'const data = require("./target/deployment.json").cell_tx.outputs_data[0];
  require("node:fs").writeFileSync("target/reference/unique-type", Buffer.from(data.slice(2), "hex"));'
mkdir -p target/admission-review
cp target/program/checked.elf target/admission-review/unique.elf
pin=$(awk '$2 == "target/admission-review/unique.elf" { print $1 }' "$lab/programs.sha256")
previous=4e3fb7401b7378995a2978dedfc4be3aea7a1619d5b20bb00215e0465755e5a5
test "$(grep -Fc "$previous" node/src/main.rs)" = 1
sed -i "s/$previous/$pin/" node/src/main.rs
export UNIQUE_RESEARCH=1
args=(--admission)
sha256sum --check "$lab/programs.sha256"
export RUN_DIR="$stage/receipts"
mkdir "$RUN_DIR"
if [[ ${1:-} == --fresh ]]; then
    test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)"
    cargo run --locked --manifest-path node/Cargo.toml -- "${args[@]}"
    binary=$(sha256sum "$CKB_BIN" | cut -d' ' -f1)
else
    binary=4920513cd602d55393c860a20502a1b20b472a8d5b81d06f63579933585c21bb
fi
verify_receipt() {
    node -e 'const assert = require("node:assert/strict");
    const data = require("./receipts/signed.json");
    assert.equal(data.revision, process.argv[1]);
    assert.equal(data.binary_sha256, "0x" + process.argv[2]);' "$(cat node/ckb.rev)" "$binary"
    cargo test --locked --manifest-path node/Cargo.toml receipts::replay_fresh_chain -- --ignored --exact | tee replay.log
    grep -Fq 'test result: ok. 1 passed; 0 failed;' replay.log
}
if [[ ${1:-} == --fresh ]]; then
    verify_receipt
    mkdir -p "$repo/target"
    trial=$(mktemp -d "$repo/target/argument-cost.XXXXXXXX")
    cp "$RUN_DIR/signed.json" "$trial/"
    echo "Verified receipt $trial/signed.json"
else
    node "$lab/pairs.mjs"
    for file in signed.json repeat.json; do
        cp "$lab/$file" "$RUN_DIR/signed.json"
        verify_receipt
    done
fi
