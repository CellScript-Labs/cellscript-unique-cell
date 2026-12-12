# CellScript feedback register

Compiler [1f465296](https://github.com/CellScript-Labs/CellScript/tree/1f465296582894c0269e890a6fd05c8f9fc1e1b8).
Run `./scripts/check.sh` and inspect the [controls](docs/controls.json),
[primary rows](docs/results.json) and [harness](tests/support/controls.rs).
No incorrect verdict, unsupported compiler fallback or strict metadata
failure was observed in this matrix.

## UC-01 · P2 · Exact short Script arguments

A protocol may compare the first 20 bytes of a computed digest to the
complete Type args. The available exact 32-byte getter does not express
this width. The [selected source](src/unique.cell) checks the Script size
and reads canonical offsets 53 through 72. A typed alternative reconstructs
the Script with an explicit 20-element array and compares hashes. The
latter uses 14,664 ELF bytes and 1,672,230 cycles across the 54 cases,
versus 13,128 bytes and 1,250,280 cycles. Both keep bad arguments at exit 6.

A general bounded Script args view could compare an exact length and
digest prefix while leaving the rejection code under source control.
Test zero, 19, 20, 21 and 4,097 bytes and all 20 one-byte corruptions.
Keep a typed short read separate from a prefix match accepting a suffix.

## UC-02 · P2 · Group ordinal and absolute index

The preimage commits the absolute output ordinal. The value of
`ckb::cell_output_index(source::group_output(0))` is group-relative in
the [pinned lowering](https://github.com/CellScript-Labs/CellScript/blob/1f465296582894c0269e890a6fd05c8f9fc1e1b8/src/codegen/runtime/cell_data.rs).
The current implementation scans global output Type hashes once, justified
by the group-count check. A separate global count plus scan costs 312,727
cycles at index 256, versus 171,282 when stopping at the match. Test
`wrong-group-index` alongside `absolute-output-256`.

Document the coordinate explicitly in diagnostics and examples. A reusable
checked mapping from group members to absolute positions should account
for repeated group members and the cost of walking global outputs.
This is an authoring and performance issue. The ordinal itself is correct
for its source.

## UC-03 · P2 · Stack cost

The ordinary build peaks at 3,488 observed stack bytes, 1,344 above the
Data1 and Data2 Rust controls. Disabling inlining raises that to 4,672.
The main program touches fewer guest pages than either Rust control.
Keep the metrics separate. Investigate frame lifetime and reuse around
packed hashing and short Script reads before changing lowering. This
comparison cannot attribute a version regression without another compiler
pin.

## Boundaries

The upstream tests, real CKB-VM pairs and local creation-and-spend controls
cover script execution. The compiler report records no live-chain proof.
A deployment identity change still needs wallet and indexer support.
Independent admission, node and compiler-version experiments have separate
evidence requirements.
