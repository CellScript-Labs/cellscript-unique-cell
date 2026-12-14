#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
./scripts/prepare.sh
cmp .deps/cellscript/examples/checked-bytes/checked.cell src/checked.cell
cargo fmt --check
cargo run --locked
cmp docs/compiler.json target/compiler.json
cargo test --locked --tests -- --test-threads=1
./scripts/upstream.sh
