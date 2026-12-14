#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript checkout with the pinned compiler commit}")
: "${CELLC:?provide the absolute path of cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" && $# == 2 ]]
source_pin=$(cat "$lab/driver.rev")
pin=$(cat "$lab/compiler.rev")
[[ "$(git -C "$compiler" rev-parse "$pin^{commit}")" == "$pin" ]]
mode=$2
if [[ $mode == --fresh ]]; then
    : "${CKB_BIN:?provide the integration node pinned in node/ckb.rev}"
else
    archive=$(realpath "$mode")
fi
mkdir -p "$repo/target"
workspace=$(mktemp -d "$repo/target/role-source.XXXXXXXX")
trap 'rm -r -- "$workspace"' EXIT
evidence=$(mktemp -d "$repo/target/role-measurements.XXXXXXXX")
cp "$lab"/{compiler,driver}.rev "$evidence/"
for scene in shared-witness derived-id; do
    stage="$workspace/$scene"
    mkdir "$stage"
    cd "$stage"
    git -C "$repo" archive "$source_pin" research/shared-witness research/derived-id | tar -xf -
    git -C "$repo" archive "$(cat research/shared-witness/base.rev)" research/producer | tar -xf -
    host=$(cat research/producer/source.rev)
    [[ "$host" == "$(cat research/derived-id/source.rev)" ]]
    git -C "$repo" archive "$host" | tar -xf -
    git apply --unidiff-zero --whitespace=error-all research/producer/hooks.patch
    if [[ $scene == shared-witness ]]; then
        git apply --unidiff-zero --whitespace=error-all research/shared-witness/experiment.patch
        cp research/producer/{producer,result_replay}.rs research/shared-witness/{accept.cell.in,notice.cell} node/src/
        project=research/producer/project.mjs
    else
        cp research/derived-id/{producer.rs,result_replay.rs,accept.cell} node/src/
        project=research/derived-id/project.mjs
        sed -i 's/cellscript-role-analysis-v2/cellscript-role-analysis-v3/' "$project"
    fi
    "$repo/scripts/study-deps.sh" "$repo"
    for item in ckb:node/ckb.rev cellscript:compiler.rev upstream:upstream.rev; do
        [[ "$(git -C ".deps/${item%:*}" rev-parse HEAD)" == "$(cat "${item#*:}")" ]]
    done

    # Only expose libraries already pinned transitively by the fixture.
    git apply --whitespace=error-all "$lab/observer.patch"
    git -C "$compiler" archive "$pin" tests/support/{cost_trace,cost_measurement,memory_observer}.rs |
        tar --strip-components=2 -xf - -C node/src
    cp "$lab/role_observer.rs" node/src/
    printf '\n#[path = "role_observer.rs"]\nmod role_observer;\n' >>node/src/receipts.rs
    sed -i '/replay_groups(&vm, "notice", signed, &tx)?;/a\    role_observer::observe(&vm, &tx, &dir)?;' node/src/result_replay.rs
    export RUN_DIR="$evidence/$scene"
    export CARGO_TARGET_DIR="$repo/target/role-reads-$scene"
    mkdir "$RUN_DIR"
    if [[ $mode == --fresh ]]; then
        cargo run --locked --manifest-path node/Cargo.toml -- --producer
    else
        cmp "$archive/compiler.rev" "$lab/compiler.rev"
        cmp "$archive/driver.rev" "$lab/driver.rev"
        cp "$archive/$scene/signed.json" "$RUN_DIR/"
    fi
    cargo test --locked --manifest-path node/Cargo.toml -- receipts::notice_groups --exact --nocapture | tee "$RUN_DIR/vm.log"
    grep -Fq 'test result: ok. 1 passed' "$RUN_DIR/vm.log"
    cd "$RUN_DIR"
    node "$stage/$project"
    node "$lab/compare.mjs" "$scene"
    if [[ $mode != --fresh ]]; then
        cmp reads.json "$archive/$scene/reads.json"
    fi
done
echo "Role evidence in $evidence"
