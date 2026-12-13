# Ordinary wallet signatures across three Type programs

The same secp256k1 wallet procedure signs a deployment that uses the
original Unique Cell Type and a separate notice experiment that uses two
native Types. Both use one funding input. The notice adds a second
witness. This study checks what the wallet signs and what each Type can
establish independently.

## Signed evidence

| Local CKB 0.207.0 trial | External Unique Cell and native reader | Native publisher and native reader |
| --- | ---: | ---: |
| Signed cases | [7](derived-id/signed.json) | [9](shared-witness/signed.json) |
| Committed application transactions | 1 | 1 |
| Additional accepted dry runs | 1 | 0 |
| Expected rejections | 5 | 8 |
| Generated SDKs | 2 | 4 |
| Digest comparisons | [14](derived-id/wallet.jsonl) | [36](shared-witness/wallet.jsonl) |
| Lock group cycles | 1,716,864 | 1,699,444 |
| Producer Type cycles | 41,995 | 4,504 |
| Reader Type cycles | 9,245 | 11,265 |
| Whole transaction cycles | 1,768,104 | 1,715,213 |

[A second external deployment](repeat/derived-id/signed.json) measured
1,702,920 Lock cycles and 1,754,160 total cycles. [The second notice](repeat/shared-witness/signed.json)
measured 1,716,402 Lock cycles and 1,732,171 total cycles. Each Type
repeated its first cycle count. The [pair checks](pairs.mjs) require
different funding keys and transaction hashes, matching program
identities and identical rejection sets. Across both rounds, 32 signed
cases yielded 100 digest comparisons, including 26 Type refusals.

Each native program produces identical ELF bytes in Developer and Architect
modes. The native Unique Cell reader is 2,528 bytes. The notice publisher
and reader are 2,336 and 4,224 bytes. The two columns have different
semantics, script identities, wallet keys and transactions. The cycle
counts describe the specific signed transactions.

### What the wallet covers

[The Rust exporter](export.rs) runs after the pinned replay has recovered
the signer and checked the spending Lock. It records the complete packed
transaction and the consumed Cell. Each generated SDK independently
resolves the actual Lock group, normalizes the 65-byte signature in the
first witness and reconstructs the digest. The [checks](check.mjs) also
reject a different OutPoint or Lock hash. Changing only the normalized
signature bytes preserves the digest. Actual signature verification
still belongs to the Lock.

The [extra witness](../shared-witness/) contains an eight-byte notice.
The publisher checks the header. The reader checks the overlapping
version byte and the following sequence. The wallet covers the full
extra, including its little-endian length. The separately signed header,
sequence and length controls retain the same raw transaction hash.
All three change the wallet digest and fail at the expected Type. A
valid wallet signature alone cannot establish a valid publication.

### What a reader can claim

The [derived ID rules](derived-id/rules.json) bind the original producer
Script, its CellDep, the first packed input, the absolute output index
and the identifier consumed by the native reader. Changing output data
while preserving the identifier is accepted in a separate signed dry
run. A request for an unestablished typed result remains unknown under
RC305. The Type and wallet have external implementations, so the
advisory report retains two RC302 findings.

The [shared witness rules](shared-witness/rules.json) bind the native
Notice output to a closed role and check two independent interpretations
of the extra slot. Contradictory requirements produce conflicts. The
wallet remains external and the overall report stays unknown under
RC302. Both trials require the actual Script groups to execute.

## Replay

Use Node 22.18 or newer, Rust 1.97.1, Git, GNU sed and sha256sum.
Build `cellc` at [compiler.rev](compiler.rev). From the repository root run

```sh
./scripts/prepare.sh --node
export CELLC=/absolute/path/to/cellc
research/role-wallet/replay.sh --archive
research/role-wallet/replay.sh --repeat
export CKB_BIN=/absolute/path/to/ckb
research/role-wallet/replay.sh --fresh
```

The [launcher](replay.sh) stages the [pinned drivers](driver.rev)
under a disposable checkout. The [repository compiler pin](../../compiler.rev)
identifies the Rust measurement helper used by those drivers. The
separate [study compiler](compiler.rev) builds the native Types, checks
their artifacts, analyzes the roles and generates the SDKs.

Each command verifies the [twelve stored files](receipts.sha256). The
archive and repeat commands select the first and second pairs respectively.
Each checks the signatures, replays every selected case in CKB-VM and
compares the rules and wallet records byte for byte. Fresh mode needs the
[pinned node](../../node/ckb.rev). It starts disposable local chains
and keeps new receipts in unique directories under `ROLE_CACHE` or
`target/role-wallet`. Fresh OutPoints and wallet keys vary.
