# Observing a Recipe reader on a signed transaction

**Execution pending.** This fixture targets
[CellScript 4542e05e](https://github.com/CellScript-Labs/CellScript/commit/4542e05e0ce653b48394f4da43bccc99d060d2a6)
and role analysis v3. The historical deployments keep their original pins
and receipts. Neither supplies execution evidence for this comparison.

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

A successful replay concerns these exact transactions and programs.
Static site ordinals do not locate a particular instruction in arbitrary
code. Runtime observations establish what bytes reached the reader on the
observed path. Neither layer grants exclusive credit or a general guarantee
about external code. The wallet remains opaque in both static reports.
