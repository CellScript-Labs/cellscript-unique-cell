#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
file=node/src/receipts.rs
test "$(grep -Fc 'ensure!(lock["code_hash"] ==' "$file")" = 1
sed -i '/ensure!(lock\["code_hash"\] ==/r '"$REVIEW_EXPORT" "$file"
