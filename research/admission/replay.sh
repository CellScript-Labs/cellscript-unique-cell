#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# The two archived ELF identities must be reproduced from the original project.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
lab=research/admission
compiler=$(realpath "${1:?supply a checkout containing the research compiler revision}")
if [[ -z ${2:-} ]]; then ./scripts/prepare.sh --sdk; fi
sdk=$(realpath "${2:-.deps/ckb-sdk-rust}")
mkdir -p target
stage=$(mktemp -d "$root/target/admission.XXXXXXXX")
git archive "$(cat "$lab/translation.rev")" | tar -x -C "$stage"
cd "$stage"
"$root/scripts/study-deps.sh" "$root"
"./$lab/replay.sh" "$compiler" "$sdk"
# The live runner reads the already verified program from this path.
mkdir -p "$root/target/admission-review"
cp target/admission-review/unique.elf "$root/target/admission-review/"
echo "Verified artifacts and SDKs in $stage/target/admission-review"
