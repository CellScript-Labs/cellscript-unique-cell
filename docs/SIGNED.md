# Signed creation and immutable records

## Reproduce

Run from the repository root with the [baseline tools](../README.md).
The [receipt replay](../scripts/replay-signed.sh) rebuilds the compiler
output and runs against [archived public transactions](signed.json).
It needs the pinned CKB source tree for the integration genesis. After
checkout and dependency fetch the replay uses no node or network service.

```sh
./scripts/replay-signed.sh
CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --manifest-path node/Cargo.toml --all-targets -- -D warnings
```

To create a fresh trial, point `CKB_BIN` at a trusted local build from
[the CKB pin](../node/ckb.rev). With that variable unset, the wrapper
builds the node with Rust 1.95.0 and requires the upstream CKB build
prerequisites. The test uses a temporary integration chain on loopback.
Use an isolated host with free local ports. No public RPC, funds or wallet
credentials are needed.

```sh
CKB_BIN=/absolute/path/to/ckb ./scripts/node.sh
```

The wrapper records public receipts under a new `target/devnet.*`
directory and replays them immediately. The node data directory is
removed on exit. The [runner](../node/src/main.rs) generates a fresh
secp256k1 key in memory for each trial. Transaction hashes, signatures,
headers and signature verification costs can change. Fresh runs never
overwrite the reviewed archive.

## What ran

Both trials used CKB 0.207.0 at [f7fa443](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea)
with separate local executables. The current binary SHA-256 is
`4920513cd602d55393c860a20502a1b20b472a8d5b81d06f63579933585c21bb`.
The runner checks the version and short revision and records the actual
binary hash. Local builds may have different binary hashes. The pinned
integration genesis supplies the real secp Lock and its dependency group.

Each trial deploys both ELFs at block 33 using local faucet inputs and
an always-success Lock for the code Cells. Each code output receives
the ELF byte length plus 100 CKB, leaving room above the minimum.
This is a local testing layout. Deployment outputs 2 through 4 each fund
one secp wallet input of 1,001 CKB. Three independent signed creations
committed at heights 36, 39 and 42.

| Transaction | Output 0 | Output 1 | Output 2 | Packed bytes |
| --- | --- | --- | --- | ---: |
| Original | 800 CKB change | Data1 record | — | 583 |
| CellScript | 800 CKB change | Data2 record | — | 583 |
| Mixed | 600 CKB change | Data1 record | Data2 record | 815 |

Each record holds 200 CKB and the same example data
`0807426974636f696e03425443`. Each fee is 1 CKB. Each transaction contains
one 85-byte WitnessArgs with a 65-byte recoverable signature. Both Types
are parameterless, so the wallet owns the entire populated witness field.
The program identities match the upstream ELF and the relevant Data2
build. Deployment outpoints belong to these local trials.

For each submitted transaction the runner requires successful dry run,
matching transaction hash, committed witnesses, expected live outputs
and consumed inputs. The ten negative controls per trial stop at dry run.
All controls other than the explicitly unsigned cases have fresh signatures.

| Negative control | Cases per trial | Failing group | Exit |
| --- | ---: | --- | ---: |
| Omit wallet signature | 3 | Input 0 Lock | −2 |
| Compute final ID for index 0 | 3 | Last output Type | 6 |
| Duplicate the record | 2 | Output 1 Type | 8 |
| Spend an existing record into the other deployment | 2 | Input 0 Type | 4 |

The spend tests run in both directions. Each candidate successor ID is
valid for its new position. The successor group exits 0 in isolation.
The input group enforces immutability and leaves the original Cell live.
The mixed creation therefore demonstrates coexistence with new records.
It provides no path to move an existing record.

## Archived cycle measurements

The first three rows use [the public compiler](../compiler.rev).
The last three use the [separate admission archive](../research/admission/signed.json)
at [the research compiler](../research/admission/compiler.rev).

| Trial | Creation | Wallet Lock | Data1 Type | Data2 Type | Total |
| --- | --- | ---: | ---: | ---: | ---: |
| Public | Original | 1,703,187 | 42,864 | — | 1,746,051 |
| Public | CellScript | 1,696,923 | — | 18,162 | 1,715,085 |
| Public | Mixed | 1,723,302 | 42,864 | 18,899 | 1,785,065 |
| Research | Original | 1,688,859 | 42,864 | — | 1,731,723 |
| Research | CellScript | 1,712,766 | — | 20,046 | 1,732,812 |
| Research | Mixed | 1,701,943 | 42,864 | 21,959 | 1,766,766 |

The current Type uses 46 fewer cycles on each placement than the historical admission study.
Each mixed transaction requires the Data2 script to scan one extra
typed output. Different wallet signatures and funding outpoints make
the whole transaction costs unsuitable for isolating compiler changes.

## What the replay establishes

[The verifier](../node/src/receipts.rs) rebuilds the deployment with the
exact ELFs substituted for the two stored SHA-256 values. It checks
transaction hashes, block header hashes, transaction roots reconstructed
with the archived cellbases, funding references and wallet signatures.
For every signed creation it replays all groups in CKB-VM, requires their
cycles to sum to the recorded dry-run total and verifies the complete
transaction's scripts. It reconstructs each negative body, checks the
reported group and exit and replays the rejection. Five altered evidence
tests change a deployment digest, header hash, witness, Type args or exit.

This is finite local execution evidence. Offline verification omits
faucet ancestry, intermediate blocks and chain finality. A new run starts
its own genesis instance and rebuilds the same cases. The
[Recipe and ProtocolBundle study](../research/admission/README.md)
separately examines what the SDK can represent and check.
