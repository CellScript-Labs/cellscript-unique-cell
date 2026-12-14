#!/usr/bin/env bash
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${COMPILER_REPO:?path to a CellScript checkout containing compiler.rev}"
: "${CELLC:?absolute path to cellc built from compiler.rev}"
test -x "$CELLC"
command -v tsc
stage=$(mktemp -d "${TMPDIR:-/tmp}/argument-cost.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
driver=$(cat "$lab/driver.rev")
base=$(git -C "$repo" show "$driver:research/authoring-v16/source.rev")
git -C "$repo" show "$driver:research/authoring-v16/comparison.patch" > "$stage/driver.patch"
git -C "$repo" archive "$base" | tar -xf - -C "$stage"
cd "$stage"
git apply --unidiff-zero --whitespace=error-all driver.patch
git apply --unidiff-zero --whitespace=error-all "$lab/measure.patch"
"$repo/scripts/study-deps.sh" "$repo"
test "$(git -C .deps/cellscript rev-parse HEAD)" = "$(cat compiler.rev)"
test -z "$(git -C .deps/cellscript status --porcelain)"
mkdir -p target manual/src checked/src
mkdir -p target/reference
git -C .deps/upstream show "$(cat upstream.rev):deloyments/mainnet/deloyments/2024-04-03-info.json" > target/deployment.json
node -e 'const data = require("./target/deployment.json").cell_tx.outputs_data[0];
  require("node:fs").writeFileSync("target/reference/unique-type", Buffer.from(data.slice(2), "hex"));'
echo 'c196688793c80c25dc4988b9e88678cbc1902c7acffb5b93a1899dd4a69965c3  target/reference/unique-type' | sha256sum --check
git -C "$COMPILER_REPO" show "$(cat "$lab/compiler.rev"):examples/checked-bytes/checked.cell" > checked/src/checked.cell
for variant in manual checked; do
    cp "$lab/$variant.cell" "$variant/src/main.cell"
    (
        cd "$variant"
        for mode in compiled independent; do
            "$CELLC" ./src/main.cell --entry-action verify --target riscv64-elf --target-profile ckb \
                --artifact-assurance "$mode" -o "$mode.elf"
            "$CELLC" verify-artifact "$mode.elf" --verify-sources --deny-fail-closed \
                --expect-target-profile ckb --artifact-assurance "$mode"
            "$CELLC" gen-builder --target typescript --metadata "$mode.elf.meta.json" -o "$mode"
            (cd "$mode" && npm test)
        done
        cmp compiled.elf independent.elf
    )
done
export OLD_ARTIFACT="$stage/manual/independent.elf"
export NEW_ARTIFACT="$stage/checked/independent.elf"
cargo test --locked --test pair -- authoring_pair --exact --nocapture
cmp target/authoring.json "$lab/measurements.json"
node "$lab/check.mjs"
