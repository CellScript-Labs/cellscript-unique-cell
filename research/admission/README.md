# Recipe and ProtocolBundle admission

This experiment reconstructs the exact [signed transaction archive](signed.json)
at one frozen research revision. It tests Developer and Architect assurance
on an ordinary wallet signature shared with an external CKB Lock.
[The evidence](evidence.json) records both results and the actual Recipe
roles. The [historical source revision](translation.rev) remains independently
reproducible.

## Reproduce

Use [the project tools](../../README.md), Node.js with native TypeScript
support (tested with v26.13.1) and a local Git repository containing
[the compiler revision](compiler.rev). The revision may require a research
checkout. Supply a second checkout containing the [Rust SDK pin](sdk.rev)
or let the wrapper fetch the SDK. Paths below are relative to the
repository root.

```sh
./research/admission/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

[Preparation](prepare.sh) extracts the exact Git objects under
`target/admission-deps` and rejects drift in prior extracts.
The [wrapper](replay.sh) builds the public reference, reconstructs
[the package](package/Cell.toml) with the original [source revision](translation.rev)
and [frozen lock](package/Cell.lock), then compiles and verifies the two
artifacts and replays the signed chain. Full generated manifests, SDKs,
metadata and maps stay in the directory printed by the script. The wrapper compares
its portable results with the checked-in ledger. Public CI needs only the
published baseline. No compiler or SDK checkout is modified.

After the replay, a fresh isolated chain can use the research artifact
through `CKB_BIN=/absolute/path/to/ckb ./scripts/node.sh --admission`.
See [the signed trial](../../docs/SIGNED.md) for node prerequisites.
Fresh runs use independent wallet keys. Admission replays the archived
chain to keep the exact transaction and signature commitments stable.

## Deployment identity

| Compiler | ELF bytes | SHA-256 |
| --- | ---: | --- |
| 1f465296 | 13,128 | `1fb8083d4008f797aaedaa35d480fa0fa192ea6101a6097891cff9abeabd731c` |
| c4a998a8 | 13,040 | `4e3fb7401b7378995a2978dedfc4be3aea7a1619d5b20bb00215e0465755e5a5` |

The research compiler's direct source build, ordinary frozen build and
independently checked artifact agree byte for byte. The public and
research ELFs differ, so we deployed and signed them separately.
The [test](check.mjs) checks the common source and six contextual reads.
The research metadata at schema 80 records 19 covered runtime obligations
and zero strict issues. Developer uses a compiled-source descriptor.
Architect binds the checked ELF to the lowering record, metadata and
source map. Each mode generates its own TypeScript builder.

## Results

| Committed transaction | Developer | Architect | Native group |
| --- | --- | --- | --- |
| Original only, 583 bytes | Declined | Declined | None |
| CellScript only, 583 bytes | Exact bytes | Exact bytes | Output 1, dependency 1 |
| Mixed, 815 bytes | Exact bytes | Exact bytes | Output 2, dependency 2 |

[The Rust runner](src/main.rs) plans each Recipe, binds funding, change
and record ports to exact Cells and checks the external Data1 identity.
The mixed path keeps the original Type as an external script and a
separate legacy output. The external-only transaction has zero native
artifacts. Both checkers enforce their one-artifact minimum. This limit
belongs to ProtocolBundle admission. The original transaction committed
on CKB and passed its separate VM replay.

For each admitted case both modes reproduce the original packed bytes,
network, raw hash and fee of 100,000,000 shannons. The sole native group
has group-relative index 0. Both generated SDKs encode the parameterless
`verify` action as zero bytes and decline a Lock entry. The materialized
transaction retains the exact 85-byte WitnessArgs with the wallet's
65-byte signature and absent Type fields.

Controls cover a signature byte changed under a stale field commitment,
reordered CellDeps (PB203), binding the Recipe to change or the legacy
output and mixing assurance modes. A commitment check alone gives no
signature validation guarantee. Materialized groups report
`execution: not-executed`. The [CKB-VM replay](../../node/src/receipts.rs)
and local node supply separate execution evidence. This case exercises
a standard one-slot wallet witness with no Type payload. Arbitrary raw
witness encodings and multi-writer layouts are outside the experiment.
