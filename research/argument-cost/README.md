# Checking a 20-byte ID after locating its Type Script

The [candidate](checked.cell) uses `present_type_args_equal` to compare
the first 20 digest bytes against the complete argument field. The search
for the output has already checked Type presence and matched the running
Script hash. The helper receives the same absolute output index. A caller
without that guarantee should use `type_args_equal` or `type_args`. The
presence-dependent helper stops on a missing Type.

The [manual control](manual.cell) computes an argument offset and length
and copies the comparison loop into the application. The rewrite removes
seven lines and all knowledge of the packed Script header from the Type.
The [earlier measurement](../authoring-v16/) retains its extra presence
check and its original compiler pins.

## Matched execution

Both programs use [the same compiler](https://github.com/CellScript-Labs/CellScript/commit/522454a41a74d99dc9dc14c495c4794647ce0028).
Developer and Architect builds produce identical ELF bytes for each
source. Both sources have the same EffectFacts, 19 ProofPlan records and
zero reported soundness issues. The generated SDK manifests reproduce each
entry's runtime access records, including source provenance.

| Across 54 cases | Original Data1 | Manual Data2 | Checked Data2 |
| --- | ---: | ---: | ---: |
| Successful cases | 14 | 14 | 14 |
| Group cycles, sum | 2,593,761 | 1,247,202 | 1,246,680 |
| Instructions, sum | 971,103 | 308,848 | 308,695 |
| Largest observed stack in bytes | 2,144 | 2,448 | 2,432 |
| Largest touched guest pages in bytes | 573,440 | 24,576 | 24,576 |
| ELF bytes | 29,528 | 12,968 | 12,952 |

All three programs returned the expected numeric exit in every case.
The checked version saved 4 to 10 cycles and 16 stack bytes in every
comparison with the manual version. Its code Cell needs 16 fewer bytes
of occupied capacity at equal Lock and Type. The program SHA-256 and
Data2 code hash change. Of 54 packed transactions, only the destruction
case has the same byte string under both Data2 deployments.

The [harness patch](measure.patch) also runs the two CellScript programs
under one synthetic Type hash. It supplies the same code OutPoint, code
Cell header, capacity, packed transaction with witnesses and resolved
input bytes to separate test contexts. Only the code payload differs.
The harness checks the loaded program digest, each group exit and stepped
versus authoritative cycles. The same cycle and instruction counts, stack
and page figures hold case by case in this comparison. The synthetic
dependency only isolates cost. Replacing code at a live OutPoint would
require a different deployment. See [every measurement](measurements.json).

## Signed local trials

The [first receipt](signed.json) and [repeat](repeat.json) use distinct
wallets and code deployment transactions on two isolated CKB 0.207.0
chains. Each chain committed an original creation, a checked creation and
a mixed creation. Four original and four checked controls returned
−2, 6, 8 and 4. Both mixed controls returned −2 and 6 respectively.
The [pair check](pairs.mjs) binds the wallets, program hashes and exit sets.
The Rust replay checks the signatures, complete transaction groups,
deployment bytes and node outcomes. Wallet signatures and OutPoints
differ between trials, so use the matched VM runs for cost attribution.

## Reproduce

Use a full clone of this repository, Node 22, npm, TypeScript 5.9 on
`PATH`, and the Rust toolchains in the project guides. Set
`COMPILER_REPO` to a clean CellScript checkout of [compiler.rev](compiler.rev)
with `ckb-sdk-rust` v5.1.0 beside it. Start at this repository's root.

```bash
export COMPILER_REPO=/absolute/path/to/CellScript
lab=research/argument-cost
test "$(git -C "$COMPILER_REPO" rev-parse HEAD)" = "$(cat "$lab/compiler.rev")"
(cd "$COMPILER_REPO" && cargo build --locked -p cellscript --bin cellc)
export CELLC="$COMPILER_REPO/target/debug/cellc"
./scripts/prepare.sh --node
"$lab/replay.sh"
"$lab/signed.sh"
```

The [VM driver](replay.sh) exports the harness revisions recorded at
[driver.rev](driver.rev). Its pinned test support provides the VM
instrumentation. Both sources compile with the same `CELLC`. The checked
module comes directly from the pinned compiler tree. Every build checks
source identity, denies fail-closed obligations and runs the generated
TypeScript tests. Architect mode additionally requires the independent
artifact checker. [The assertions](check.mjs) bind ELF digests, effects,
SDK evidence and the measured costs.

[Signed replay](signed.sh) checks both saved receipts offline after
dependencies are prepared. To run a fresh trial, set `CKB_BIN` to the
absolute path of the node built from `node/ckb.rev` and run
`research/argument-cost/signed.sh --fresh`. Only the verified receipt
is retained under a fresh `target/argument-cost.*` directory. The node
runs on an isolated local network. These experiments do not authorize a
production deployment.
