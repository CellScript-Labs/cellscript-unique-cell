# Scope and reproducibility

## Contract and history

The [upstream implementation](https://github.com/utxostack/unique-cell/blob/beabe978910be29e89930e2ab75f43bd8daf47de/contracts/unique-type/src/entry.rs)
counts outputs within the current script group before locating the first
matching Type in the full outputs. [262538b](https://github.com/utxostack/unique-cell/commit/262538b58f3bd45e8c5b8effded5622852821f96)
added the duplicate check, [984eab0](https://github.com/utxostack/unique-cell/commit/984eab0a7355151b30ab748ce8f5efa6d10ac299)
fixed use of the absolute index and [db8483e](https://github.com/utxostack/unique-cell/commit/db8483e25e53c4d743e45bd19ef5ab0a01118070)
shifted the business failure codes from 5/6/7 to 6/7/8.
The historical checks here use the pinned mainnet revision only.

| Ordered check | Failure exit |
| --- | ---: |
| Multiple matching group outputs | 8 |
| No matching group output, including destruction | 4 |
| ID differs or length differs from 20 | 6 |
| The same Type occurs in the inputs | 7 |

[Unique Type](../src/unique.cell) uses the consensus Type group and full
script hashes. Matching assumes the ordinary collision resistance of the
CKB hash. The group count proves one matching output exists before the
scan. Short-circuiting skips a Type hash read when no Type exists.
The first input's raw since, previous transaction hash, previous output
index and the global output index pack to 8 + 32 + 4 + 8 bytes. The
program takes the first 20 bytes of the 32-byte hash personalized with
`ckb-default-hash`. Canonical Molecule Script encoding places arguments at
byte 53. Checking the complete script length before reading them enforces
the exact argument length. No cell content format or witness is imposed.

The contract has 52 lines, 42 excluding blank lines and full-line comments.
The upstream entry, errors and startup modules have 109 lines, 87 by the
same filter. They carry different runtime and error plumbing. These counts
help identify the maintenance scope of each implementation.

## Execution evidence

The [builder](../src/main.rs) extracts the 29,528-byte mainnet ELF directly
from the archived output. It checks its SHA-256, code Cell location, lock and
occupied capacity. The [harness](../tests/pair.rs) verifies the CKB data
hash. The original code Cell retains the archived outpoint. The new code
Cell has a synthetic outpoint and the same lock layout. Each uses 61
occupied bytes beyond the ELF. The archival data establishes no current
liveness claim.

The [upstream runner](../scripts/upstream.sh) extracts the original
workspace with its original Cargo lock into a disposable directory.
The same four [unmodified tests](https://github.com/utxostack/unique-cell/blob/beabe978910be29e89930e2ab75f43bd8daf47de/tests/src/tests.rs)
run with each binary under ckb-testtool 0.10.2 using Rust host 1.97.1.
The upstream test builder uses Type hash mode. The debug and release
directory names select ELF files for its loader. Both runs match
[the frozen inventory](upstream.txt). No recompilation of the reference
ELF or modification of the upstream expectations is involved.

In the separate [54-case comparison](results.json), ckb-testtool 1.1.1
checks all transaction scripts. A cost observer at the compiler pin
measures the selected Type group, including rejected executions. Each
stepped replay must match the authoritative exit and cycle total,
with one VM and a 10 million cycle ceiling. The harness checks VM versions
1 and 2. The Rust Data2 arm keeps the exact upstream ELF and changes its
execution mode to separate that variable from the translation.

Fixtures use deterministic synthetic input outpoints, funded capacities,
a 10,000 shannon fee and an always-success user Lock. They cover indices
0, 1, 2, 17, 255 and 256, high outpoint index, relative since, wrong
preimage fields and byte order, each corrupted ID byte, short and extended
arguments, unrelated Types, opaque data, extra raw witnesses and competing
rejections. The input-forbidden case injects a matching resolved Cell to
exercise the final guard. That synthetic history is distinct from the
verified creation-and-spend replay below. Normalization removes only the
selected code identity and its changing dependency. It hashes the remaining
transaction, witnesses, resolved input Cells and input data, checks equal
transaction sizes and rejects duplicated fixtures.

| Selected group | Accepted cycles | Rejected cycles | All cycles | ELF bytes | Stack bytes | Touched bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust Data1 | 1,069,478 | 1,524,283 | 2,593,761 | 29,528 | 2,144 | 573,440 |
| Rust Data2 | 1,068,957 | 1,523,222 | 2,592,179 | 29,528 | 2,144 | 573,440 |
| CellScript Data2 | 591,345 | 658,935 | 1,250,280 | 13,128 | 3,488 | 24,576 |

All arms produce 14 acceptances and 40 rejections, with equal exits on all
54 inputs. The total primary cycles fall 51.80% against deployed Data1 and
51.77% against the Data2 control. The 20 individual byte flips and the
large-index cases make this a deliberately uneven test distribution.
Accepted whole-script cycle sums are 1,191,080, 1,190,484 and 712,392
respectively. Rejected whole-script totals are unavailable and recorded
as null. Stack is maximum observed stack-pointer displacement. Touched
bytes count guest pages, including loaded program and runtime accesses.
Neither metric represents host RSS or a universal bound. Peak stack grows
1,344 bytes. Occupied code capacity falls from 29,589 to 13,189 CKB.

## Existing cells and coexistence

The three mixed fixtures preserve an extra Data1 group with its own ID
and include both code dependencies. Two accept in either output order.
The third has a valid old group and a bad primary ID. The whole transaction
rejects. Independent group observations permit different cycles when the
legacy implementation encounters a different preceding script.

[The separate lifetime replay](legacy.json) spends the exact outpoint of
a locally verified creation. Reusing its ID on the new Type rejects with
6. Recomputing the ID for the next transaction passes the new Type check.
Both attempted spends fail the old Type with 4. Its immutable record
cannot be moved. A new deployment needs new records and explicit client
indexing policy. This test assesses script execution without chain inclusion.
[The signed trials](SIGNED.md) separately check the consumption rule and
wallet signature on a local node in both directions.

## Compiler evidence

[The compiler report](compiler.json) freezes the source, ELF, ProofPlan and
effects. The [build path](../src/lib.rs) denies unsupported executable
surfaces. All 19 runtime obligations are covered and strict checks report
zero issues. The independent checker verifies artifact binding, structure,
lowering records and typed semantics. Its own report excludes VM execution,
chain evidence and semantic equivalence. Those checks do not establish
business equivalence. EffectFacts has six reads covering the current script,
group counts, input outpoint and since, and output Type access. Lifecycle
and process-operation lists are empty.

[Three controls](../tests/support/controls.rs) change one aspect each.
The same 54 fixture digests and expected exits are checked in every run.
[The control summary](controls.json) pins each source, ELF and detailed
measurement digest. Individual rows are generated under `target/controls/`.

| Data2 variant | Cycles | Index 256 | ELF bytes | Stack bytes |
| --- | ---: | ---: | ---: | ---: |
| Selected | 1,250,280 | 171,282 | 13,128 | 3,488 |
| Count outputs before scanning | 1,631,288 | 312,727 | 13,176 | 3,504 |
| Reconstruct and hash expected Script | 1,672,230 | 178,674 | 14,664 | 4,576 |
| Disable inlining | 1,251,513 | 171,304 | 13,160 | 4,672 |

Counting all outputs independently is redundant after group cardinality
is known. Stopping on the unique match saves 23.36% across this sample.
Inlining the private helper saves 32 ELF bytes and 1,184 stack bytes.
The alternative Script construction also passes the controls but requires
a second hash. These data measure residual abstraction costs in this source.
