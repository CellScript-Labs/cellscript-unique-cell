# A notice shared by two Type groups

This experiment uses the Unique Cell signing harness to test independent
Script groups on a disposable CKB 0.207.0 chain. The notice is a separate
non-financial example. It changes no Unique Cell protocol rule.

The [publisher](notice.cell) creates one Notice at output zero with
sequence 1. The [reader](accept.cell.in) requires exactly two outputs,
checks the publisher's complete Script hash including its `notice/v1`
arguments, identifies its own group at output one, and reads eight bytes
as a little-endian sequence. The standard secp256k1 Lock signs the raw
transaction. Each variant is signed independently.

## Reproduction

Prepare the [repository dependencies](../../README.md) including the pinned
integration CKB checkout. Use the Rust toolchain in this repository, Node
22 and an absolute path in `CELLC` to the compiler built at
[compiler.rev](compiler.rev). The original node harness and its Rust
dependencies use [source.rev](source.rev). Its helper library stays at
the original pin. Only the selected compiler builds the two Type programs.

Run `./replay.sh` to check [signed.json](signed.json). It rebuilds both
programs and compares each ELF with its deployed Cell data, reconstructs
genesis and the two recorded block commitments, checks the wallet signatures,
replays all three groups, checks each rejection by group and exit code and
recomputes the [reviewed role rules](rules.json). The harness patch applies
only to a disposable source archive. Outputs go under the local target
directory. To generate a new wallet, deployment and signed cases, set
`CKB_BIN` to the pinned integration binary and run `./replay.sh --fresh`.

| Archived group | Cycles |
| --- | ---: |
| Wallet Lock | 1,700,039 |
| Publisher Type | 1,249 |
| Reader Type | 10,435 |
| Whole transaction | 1,711,723 |

The archived group sum equals the node measurement. A separate fresh replay
used 1,694,426 cycles. Both Type groups matched the archived costs. The
wallet cost depends on the new signature. These observations cover only
this transaction shape.

| Changed transaction | Rejecting group | Exit |
| --- | --- | ---: |
| Missing publisher | Output 1 Type | 12 |
| Publisher domain changed to v2 | Output 1 Type | 13 |
| Sequence changed to 2 | Output 0 Type | 3 |
| Duplicate publisher output | Output 1 Type | 11 |
| Reader substituted for publisher | Output 0 Type | 13 |

## Scope of the result

The [projection](project.mjs) checks the selected Type artifacts and their
shared schema against the concrete transaction. It pins exact handles, code
dependencies, output zero and the complete data. The two Type obligations
pass. The standard Lock remains outside independent CellScript artifact
admission, so the complete advisory verdict is `unknown` with RC302. A
deliberately stale expected sequence produces RC210 and a conflict despite
that unknown. Both report files remain in the run directory.

A fresh deployment derives fresh handles from its local build. For the
archive, the generated rules must equal the separately recorded pins. An
application should source pins from its own reviewed policy. The reader
checks the complete Script hash on chain. Exact CellDep OutPoints are
checked by the offline policy and bound by the signature. These checks
provide no general result contract for an arbitrary external program.
