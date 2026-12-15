# Unique Cell in CellScript

[Signed replay on 0.40](research/checked-v17/) covers 1 entry and 19 proof records in each admission mode. Both modes passed 10 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

**Default build at ff66ab05** · The [Unique Type](src/unique.cell) passes a proven output coordinate to the exact 20-byte comparator. Named errors preserve the duplicate, absent, invalid and forbidden input checks in order. All 54 paired exits match. The translated ELF is 12,648 bytes and its peak observed stack is 2,432 bytes. The [signed trial](docs/SIGNED.md) reproduced original, translated and mixed creations plus ten rejection controls.

[20-byte argument checks](research/argument-cost/) saved 4 to 10 cycles per case and 16 stack bytes across 54 matched VM runs. Two local deployments verified the changed program identity.

**[Wallet signatures and producer results](research/role-wallet/)** · Across four local deployments the SDKs checked 32 signed cases, including 26 valid wallet signatures on transactions refused by the Type scripts.

**[0.40 deployment replay](research/current/)** · Each assurance mode rebuilt 2 signed transactions exactly. The ELF shrank by 72 bytes.

This independent [Grand Translation](NOTICE.md) project implements the
[Unique Type](src/unique.cell) from [utxostack/unique-cell](https://github.com/utxostack/unique-cell).
The reference is [beabe978](https://github.com/utxostack/unique-cell/tree/beabe978910be29e89930e2ab75f43bd8daf47de)
by CELL Studio and contributors Dylan Duan and Tom Wang. Upstream code is
[MIT licensed](licenses/unique-cell-MIT.txt). New work uses [MIT](LICENSE).

**Research status.** All four unchanged upstream tests pass with each ELF.
In the local CKB-VM comparison, all 54 primary cases agree on acceptance
and exit code. Existing Unique Cells remain immutable. Using the new
program changes the deployment identity. Production use requires separate
review and authorization.

Two [signed local node trials](docs/SIGNED.md) each committed an original,
a CellScript and a mixed creation and rejected ten controls. A separate
[Recipe and ProtocolBundle study](research/admission/README.md) at
`c4a998a8` rebuilds the native and mixed transactions byte for byte in
Developer and Architect modes. An external-only creation still runs on CKB
and falls outside both assurance modes.

## Maintainer Invitation

We invite the original authors and maintainers to contribute, claim this
implementation, or take over its long-term maintenance. We can arrange
maintainer access, hand over responsibility and, with both parties' agreement,
transfer this repository and its complete history to your preferred GitHub
organisation. We are happy to continue supporting the project through
CellScript compiler and developer tooling improvements. Until agreed, this
independent research has no implied upstream endorsement or affiliation.

## What the Type enforces

The [parameterless action](src/unique.cell) accepts exactly one output of
the current Type and forbids any input of that Type. The 20-byte Script
argument is the prefix of the CKB hash of the first serialized CellInput
followed by the absolute output index encoded as a little-endian `u64`.
Cell data can contain arbitrary bytes. The action reads no witness and
requires no entry envelope. The spending Lock still controls authorization.
Off-chain token metadata conventions and first-record selection stay
outside this Type.

[Mixed transactions](docs/legacy.json) illustrate the migration boundary.
A legacy Data1 output and a new Data2 output can be created together.
Trying to spend a verified old output into a new one always encounters the
old Type's rejection, even when the new ID is correct. Indexers and clients
must deliberately recognize the new deployment.

## Run the comparison

On Linux, install Git, Bash, GNU coreutils, tar and a Rust host build
environment. The scripts check both pinned source revisions, build with
locked dependencies, validate strict metadata and independent artifact
evidence, replay CKB-VM fixtures and run the original tests. Builds and
generated evidence stay under `target/`. Fresh dependency checkouts live
under `.deps/`. The signed verifier uses `node/target/`.

```sh
rustup toolchain install 1.97.1 --profile minimal --component rustfmt,clippy
./scripts/check.sh
./scripts/replay-signed.sh
CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings
```

See the [method and results](docs/VERIFICATION.md), [fixture evidence](docs/results.json),
[compiler inventory](docs/compiler.json), [optimization controls](docs/controls.json)
and [CellScript feedback](CELLSCRIPT_FEEDBACK.md). The [source pins and attribution](NOTICE.md)
identify the exact inputs for a maintainer handover. The checked-in
snapshots are reviewed expectations. The runners write new measurements
separately and fail when an expectation changes.
