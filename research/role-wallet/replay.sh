#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${CELLC:?point CELLC at the native cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
archive="$lab"
mode=${1:---archive}
case $mode in
    --fresh) : "${CKB_BIN:?provide the pinned CKB executable}" ;;
    --repeat) archive="$lab/repeat"; mode=--archive ;;
    --archive) ;;
    *) exit 2 ;;
esac
(cd "$lab" && sha256sum -c receipts.sha256 && node pairs.mjs)
cache=$(realpath -m "${ROLE_CACHE:-$repo/target/role-wallet}")
mkdir -p "$cache"
work=$(mktemp -d "$cache/trial.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
git clone -q --shared --no-checkout "$repo" "$work/tree"
cd "$work/tree"
git checkout -q --detach "$(cat "$lab/driver.rev")"
"$repo/scripts/study-deps.sh" "$repo"
for item in ckb:node/ckb.rev cellscript:compiler.rev upstream:upstream.rev; do
    test "$(git -C ".deps/${item%:*}" rev-parse HEAD)" = "$(cat "${item#*:}")"
done
mkdir -p target
for name in derived-id shared-witness; do
    driver=research/$name
    cp "$archive/$name/"{signed,rules}.json "$driver/"
    # Include the export only inside the test that checks each signature.
    export REVIEW_EXPORT="$lab/export.rs"
    sed -i '/^cargo test /i bash "$REVIEW_HOOK"' "$driver/replay.sh"
    export REVIEW_HOOK="$lab/capture.sh"
    if [[ $name == derived-id ]]; then
        export CARGO_TARGET_DIR="$cache/target-derived"
    else
        export CARGO_TARGET_DIR="$cache/target-shared"
    fi
    "$driver/replay.sh" "$mode" | tee "$work/$name.log"
    dir=$(sed -n 's/^.* evidence at //p' "$work/$name.log")
    [[ "$dir" == "$work/tree/target/"* && -f "$dir/wallet.jsonl" ]]
    (
        cd "$dir"
        contracts=(accept)
        if [[ $name == shared-witness ]]; then contracts+=(notice); fi
        for contract in "${contracts[@]}"; do
            source="$contract.cell"
            if [[ $name == shared-witness ]]; then source="$contract/$contract.cell"; fi
            "$CELLC" "$source" --target riscv64-elf --target-profile ckb --artifact-assurance compiled -o "$contract-compiled.elf"
            cmp "$contract.elf" "$contract-compiled.elf"
            for mode in compiled independent; do
                artifact="$contract.elf"
                if [[ $mode == compiled ]]; then artifact="$contract-compiled.elf"; fi
                "$CELLC" gen-builder --target typescript --metadata "$artifact.meta.json" -o "wallet-$contract-$mode"
            done
        done
        node "$lab/check.mjs" "$name"
    )
    if [[ $mode == --archive ]]; then
        cmp "$dir/wallet.jsonl" "$archive/$name/wallet.jsonl"
    else
        out=$(mktemp -d "$cache/$name.XXXXXXXX")
        cp "$dir"/{signed.json,rules.json,wallet.jsonl} "$out/"
        echo "New $name evidence in $out"
    fi
done
