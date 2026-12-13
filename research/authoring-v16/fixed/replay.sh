#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export SOURCE_REPO=$(cd "$here/../../.." && pwd)
lab=$(mktemp -d "${TMPDIR:-/tmp}/fixed-width.XXXXXXXX")
trap 'rm -rf "$lab"' EXIT
cp "$here"/../{source.rev,compiler.rev,verify.mjs,comparison.patch,vm.sh} "$lab/"
cp -R "$here"/{source,entries.json,vm.json} "$lab/"
bash "$lab/vm.sh"
