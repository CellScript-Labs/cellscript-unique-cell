# Observing a Recipe reader on a signed transaction

**Two fresh local deployments passed.** The comparison used
[CellScript 1cc0aca7](https://github.com/CellScript-Labs/CellScript/commit/1cc0aca72963cfc32ae3f50d6d7341f0986e9873)
and role analysis v3 on CKB 0.207.0 at
`f7fa4436737756f97a24e254f22c13a36316ecea`. Each transaction below was
confirmed on its own integration chain. The ordinary VM verifier and
the stepped reader agreed on the reader's exit and cycles.

| Path | Reader cycles | All groups | Signed refusals | Static controls |
| --- | ---: | ---: | ---: | ---: |
| [Notice](receipts/shared-witness/reads.json) | 8,829 | 1,726,054 | 8 | 9 |
| [External identifier](receipts/derived-id/reads.json) | 7,951 | 1,746,708 | 5 | 8 |

The Notice reader requested 16 bytes and received the eight available
bytes, `0100000000000000`. The other reader loaded its own Type Script
with the complete 32-byte producer Script hash in the arguments. Both
readers loaded both output Type hashes. The external wallet produced
one RC302 in both reports. The external Type added a second RC302 on
the identifier path. The overall verdict remained `unknown`.

Offline reconstruction matched both reader ELFs and both `reads.json`
files byte for byte. Each temporary source directory has a different
absolute path. That changes source hashes, metadata, builder manifests
and the bundle commitment. Each run verifies its own bundle.

## Two creation contracts

The [shared witness](../shared-witness/) experiment creates an eight-byte
Notice. The two independently admitted Type entries must identify the same
output, schema and payload. A successful report must identify the exact
create and full output read in their respective metadata. The
[external creation](../derived-id/) experiment derives a 20-byte identifier
from the first input and output position. The reader's Type arguments must
contain the complete producer Script hash. Changing unrelated data stays
outside this contract. The external Type receives no native output claim.

The [observer](role_observer.rs) runs after the existing signature, packed
deployment, inclusion and group checks on the accepted transaction. Its
reader VM must have the same program digest as the admitted ELF. The
ordinary verifier and the stepped run must agree on exit and cycles.
For each relevant output syscall the observer reads the requested length
before execution, then the status, reported remaining length and actual
copied bytes on return. It compares them to the packed transaction.
An empty size probe contributes no payload evidence.

The [comparison](compare.mjs) checks those bytes against the same two
output Scripts, the rule-specific observations and the selected metadata
entries. It requires both output Type hashes and either the complete
Notice data or the producer hash inside the reader Type. It checks that
all nine contradictory native requirements and eight external controls
leave both observation maps empty. The signed rejection controls remain
in the original node drivers. The Rust host and its dependencies come
from the pinned experiment. Only the instrumented test targets use the
three measurement sources from the compiler pin. The lockfile patch
exposes the existing CKB-VM and SHA-256 versions directly.

## Reproduction

Prepare the repository's study dependencies. Use the absolute path to
the native compiler built at `compiler.rev` for `CELLC` and the pinned
local integration binary from `node/ckb.rev` for `CKB_BIN`. Run
`research/role-reads-v17/replay.sh /path/to/CellScript --fresh` for two
isolated deployments. Keep the printed evidence directory. Pass that
directory instead of `--fresh` for offline reconstruction of the signed
transactions, role checks and exact reader observations.

To verify the saved [receipts](receipts/receipts.sha256) and repeat
the comparison offline, run the following from the project root with
the same compiler and study dependencies.

```sh
(cd research/role-reads-v17/receipts && sha256sum --check receipts.sha256)
research/role-reads-v17/replay.sh /path/to/CellScript research/role-reads-v17/receipts
```

A successful replay concerns these exact transactions and programs.
Static site ordinals do not locate a particular instruction in arbitrary
code. Runtime observations establish what bytes reached the reader on the
observed path. Neither layer grants exclusive credit or a general guarantee
about external code. The wallet remains opaque in both static reports.
