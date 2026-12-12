#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR UNIQUE_RESEARCH
./scripts/prepare.sh --node
cargo run --locked
cmp target/compiler.json docs/compiler.json
cargo fmt --check --manifest-path node/Cargo.toml
cargo test --locked --manifest-path node/Cargo.toml -- --test-threads=1 --nocapture
