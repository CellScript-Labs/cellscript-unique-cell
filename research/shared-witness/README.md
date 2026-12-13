# One signed extra witness and two independent Type readers

This non-financial extension of the [notice experiment](../producer)
adds one eight-byte witness after the single input. Its two Type
groups require different parts of the same raw slot. The standard
secp256k1 wallet commits to its length and contents. This application
has its own deployments and changes no Unique Cell protocol rule.

| Participant | Required bytes | How the requirement is checked |
| --- | --- | --- |
| [Publisher](notice.cell) | Exactly eight bytes with ASCII `NTS1` at zero | Check the total length and a little-endian word, then create a Notice with sequence one. |
| [Reader](accept.cell.in) | ASCII `1` at three and little-endian u32 one at four | Check each value and the entire Notice data under the exact producer Script. |
| Wallet | Entire extra including the overlapping byte | Sign the raw transaction hash, framed first witness with a zeroed seal and framed extra. |

The packing role freezes the complete slot. Both read claims retain
the same physical ABI and commitment. The [rules](rules.json) bind
the overlapping ranges independently, together with the closed Notice
result and required output alias. A second writer receives no permission.
The two Type claims pass on the archived transaction. RC302 remains for
the wallet outside CellScript admission, so the overall static verdict
is unknown. The node and independent VM runs check all three groups.

## Signed checks on CKB 0.207.0

The [archive](signed.json) records the local deployment, signatures,
block evidence, transaction and eight refusals. The VM measured
1,720,390 wallet cycles, 4,504 publisher cycles and 11,265 reader cycles.
Their sum of 1,736,159 matches the node.
A second disposable deployment measured 1,731,775 cycles with a new
wallet signature and identical costs for both Type groups. It reproduced
all eight refusals and nine host conflicts.

| Independently signed change | Failing Type and exit |
| --- | --- |
| First header byte | Publisher 22 |
| Counter changed to two | Reader 17 |
| Appended zero | Publisher 21 |
| Missing publisher | Reader 12 |
| Changed publisher arguments | Reader 13 |
| Stale Notice | Publisher 3 |
| Duplicate publication | Reader 11 |
| Substituted producer | Reader 13 |

The first three controls keep the raw transaction fixed. For each,
the other Type still succeeds when measured separately and the old
wallet signature fails independent recovery against the expected key.
Changing only the reviewed rules also exercises nine conflicts. These
cover version, sequence, header, extent, ownership, coordinate, producer
identity, separation and stale result data. Each conflict takes priority
over the unresolved external wallet.

## Reproduction

Prepare the [pinned dependencies](../../README.md) with the integration
node checkout. Supply the absolute path of `cellc` built at
[compiler.rev](compiler.rev) in `CELLC`. With the repository Rust
toolchain and Node 22 run `research/shared-witness/replay.sh`.
The script uses the [base](base.rev) and its original harness pin,
applies [the experiment](experiment.patch) to a disposable copy and
checks the independently built programs against the deployed bytes.
Archived replay requires the same reviewed rules. Set `CKB_BIN` to
the pinned binary and add `--fresh` for new local keys and an independent
deployment. The new exact handles belong to that deployment. Production
policy must pin trusted handles separately.
