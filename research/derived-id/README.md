# One verified creation identifier across two Type groups

The original Unique Cell Type runs as an external producer. A new
[CellScript Type](accept.cell) reads the complete Type hash at output
zero and checks it against the 32 bytes of its own arguments at output
one. A standard wallet signs the transaction. This is a separate,
non-financial [#133](https://github.com/CellScript-Labs/CellScript/issues/133)
composition experiment. It changes no rule of the original protocol.

The [local deployment](signed.json) contains the exact published code bytes
from the [upstream deployment record](https://github.com/utxostack/unique-cell).
The experiment checks the immutable data hash
`2c8c11c985da60b0a330c61a85507416d6382c130ba67f0c47ab071e00aec628`.
The new deployment has its own OutPoint on the disposable chain.
Upstream ownership, licensing and attribution are recorded in the
[repository overview](../../README.md).

## Observations

The signed creation committed on local CKB 0.207.0. The independent
[offline replay](result_replay.rs) rechecked deployment data, OutPoints,
block commitments, signature recovery, execution and every group exit.
The three VM costs sum to the exact node measurement.

| Group | Cycles |
| --- | ---: |
| Wallet Lock | 1,696,609 |
| External Unique Cell Type | 41,995 |
| Native reader Type | 9,245 |
| Total | 1,747,849 |

| Independently signed variant | Result |
| --- | --- |
| Missing producer | Reader exit 12 |
| Reader with different arguments | Reader exit 13 |
| Identifier computed for another output index, reader updated to match | Producer exit 6 |
| Duplicate publication | Producer exit 8 |
| Replaced producer with reader | Reader exit 13 |
| Changed data with the identifier intact | Accepted in dry run |

The last case is intentional. The result is the 20-byte prefix of the
CKB hash of the first packed CellInput and the absolute index as a
little-endian u64. Neither program authenticates the output data.
The [native notice](../producer/README.md) is a different experiment
with a typed data obligation.

The [projection](project.mjs) checks the [archived policy](rules.json).
It exercises seven substitutions or scope changes and a request for
an unavailable typed result. No variant returns a creation observation.
The normal report records the exact identifier and Script hash, with two
RC302 unknowns for the external producer and wallet. Neither gains
CellScript artifact assurance. A successful VM exit cannot establish a
typed result from opaque code.

## Replay

Prepare the [pinned checkouts](../../README.md) including the CKB node
checkout. Build `cellc` at [compiler.rev](compiler.rev) and set `CELLC` to
its absolute path. Use Node 22 and the repository Rust toolchain. Run
`research/derived-id/replay.sh` to reconstruct the archive. The script
uses the original [utility pin](source.rev) and the same isolated
[harness hooks](../producer/hooks.patch) as the notice study.
The new compiler independently builds and verifies the reader and
runs the role analysis. To create fresh signatures and another deployment,
set `CKB_BIN` to the absolute path of the pinned integration binary and use
`research/derived-id/replay.sh --fresh`. Only the archive compares the
deployment-specific policy verbatim. Pin trusted identities independently
before accepting an application result.
