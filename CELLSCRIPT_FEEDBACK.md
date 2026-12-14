# CellScript feedback register

## Default build on 0.40 · 2026-12-14

The [Unique Type](src/unique.cell) passes a proven output coordinate to the exact 20-byte comparator. All 54 paired exits match. The translated ELF is 12,952 bytes and its peak observed stack is 2,432 bytes. The [signed trial](docs/SIGNED.md) reproduced original, translated and mixed creations plus ten rejection controls. The [compiler pin](compiler.rev) also supplies the byte access library. The check script compares the vendored module with the compiler source. Earlier studies below refer to their recorded revisions.

## Script argument cost on 0.40

At [522454a41](research/argument-cost/compiler.rev), the output search already proves Type presence. Passing the same output coordinate to `present_type_args_equal` removes the redundant check. All 54 exits match, including the original Data1 program. Fixed-identity VM pairs confirm the savings. Keep `type_args_equal` for unproven presence.
[Measurements and signed replays](research/argument-cost/) supersede the cost result below for this specific rewrite.

## Authoring v16 · Measured cost regression

54 paired VM cases retained every exit code. Total group cycles changed by 2.99%. The largest observed stack changed from 2448 to 2576 bytes. See the [pinned comparison and reproduction](research/authoring-v16/README.md). Keep the checked failure order while reducing decoder overhead before making any zero-cost claim.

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

## UC-04 · Deployment identity across compiler revisions

[The research replay](research/admission/README.md) recompiles the same
action with `c4a998a8`. Its 13,040-byte ELF differs from the 13,128-byte
public one. The checked source digest and six EffectFacts reads agree.
Both builds cover 19 runtime obligations. Two signed trials used separate
deployments and signatures. Never bind a transaction to a newly generated
artifact until the exact executable identity matches its deployed code.
A revision change that produces smaller code can still require a new
script identity. No verdict change was observed in these local trials.

## UC-05 · External-only ProtocolBundle boundary

The [admission ledger](research/admission/evidence.json) shows that a
legacy-only creation commits and replays in CKB-VM. Both modes decline
a ProtocolBundle with zero artifacts. A new record in the same transaction
allows a native artifact to be checked while the old program stays external.
Expose that distinction to callers. A wallet needs a separate external
validation path for a pure legacy transaction and for the external part
of a mixed transaction. A placeholder artifact would misstate coverage.

## UC-06 · P3 · Dependency warning

The [node crate](node/Cargo.lock) resolves generic-array 0.14.9.
Building the pinned public compiler with CLI support through
`./scripts/replay-signed.sh` reports deprecated `GenericArray::as_slice`
in `src/cli/commands.rs:1402`. The affected digest comparison is outside
the on-chain program. Check the digest binding when updating its borrowed
slice usage. Keep the compiler pin unchanged for baseline reproduction.

## Boundaries

The upstream tests, real CKB-VM pairs and local creation-and-spend controls
cover script execution. The compiler report records no live-chain proof.
A deployment identity change still needs wallet and indexer support.
[Signed node evidence](docs/SIGNED.md) and independent admission refer
to the exact transactions in the two local archives.

## 0.40 deployment identity · High for deployed clients · b52e7e278

Run [the signed comparison](research/current/) against the previous admission study. Rebuilding the same source changes the identity of 1 program. Keep the old dependencies available to spend existing Cells. A fresh deployment needs its own builders and signatures. Each assurance mode rebuilt 2 signed transactions exactly. The ELF shrank by 72 bytes. The measured effects, proof counts and admission outcomes agree. No in-place migration is claimed.

## Fixed-width follow-up

The [fixed-width replay](research/authoring-v16/fixed/README.md) matches per-case VM costs on this entry. The general helper still needs separate cost work. The pinned authoring v16 results above remain available for comparison.

## Independent Type groups and exact output results

The [signed notice fixture](research/producer/README.md) exercises role
analysis and exact producer checks at b76a5fbaa. The Type bindings pass and
the external standard Lock retains an unknown advisory status. Keep the
Lock's execution and signature checks separate. This fixture leaves
general checked external producer adapters open for #109 and #133.

### Scope of an external creation result (#109, #133)

At [d99d9bfed](https://github.com/CellScript-Labs/CellScript/commit/d99d9bfeda030d0f5b574ef11cf58e073ea034e7),
the [creation experiment](research/derived-id/README.md) checks a concrete
20-byte identifier and the hash read by a separate Type. An ungrounded typed
result returns RC305. The external groups retain RC302. A separately signed
data edit passed both VM and node dry run, confirming that the identifier
does not attest to payload content. Keep read scope and producer identity
explicit in any downstream Recipe.

## Frozen source and SDK replay at 48f9aa41b

The [dual-mode replay](research/dual-sdk/) fixes each package to
the same source closure as the signed artifact. A lock for the earlier
source failed with E2610. Regenerating the dependency-free locks once
and verifying the resulting ELF and metadata in both modes allows
reproduction without changing the earlier evidence.

## UC-07 · P2 · Separate byte views of a raw witness

Before [634ccd92f](https://github.com/CellScript-Labs/CellScript/commit/634ccd92f20178a37a05d2b22cc010f98f549ef3)
the whole-slot commitment could not express two different required byte
ranges. The [shared witness](research/shared-witness) now checks the
overlap without conferring signer or writer authority. Run its replay
to observe RC213 for an incompatible version at byte three and RC212
when a writer is substituted for a reader. Eight signed refusals and
nine application conflicts remain separate evidence.

During development, compiling the publisher in a directory that also
contained the reader added that sibling to the source inventory. The
ELF was identical but the producer handle differed from a clean replay.
Use separate input directories for independently reviewed programs.
Keep the exact handle check when replaying the same deployment.

## Ordinary wallet scope in a producer and reader transaction

**High for signing clients.** At [34bb03f4a](research/role-wallet/compiler.rev)
change the extra notice header, counter or length in the [paired replay](research/role-wallet/).
The transaction hash remains stable. A client that compares only this
hash overlooks the changed authorization. The generated SDKs in both
modes reconstruct the changed digest. Each of the re-signed transactions
still fails the relevant Type rule. Keep wallet coverage, role analysis
and actual Type execution separate in user-facing diagnostics.

**Remaining cost for integrators.** The harness exports the packed
transaction, previous output and data separately for each signature.
The client must authenticate that resolution. The original producer can
establish the creation identifier, while the output data remains
unconstrained. A report that treats the external wallet as unknown still
requires explicit signature verification.
