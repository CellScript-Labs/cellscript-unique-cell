# Attribution and handover

* Unique Cell is copyright (c) 2024 CELL Studio. [Original MIT notice](licenses/unique-cell-MIT.txt).
  Dylan Duan authored the [on-chain entry](https://github.com/utxostack/unique-cell/blob/beabe978910be29e89930e2ab75f43bd8daf47de/contracts/unique-type/src/entry.rs).
  The Git history at [upstream.rev](upstream.rev) also credits Tom Wang.
  Preserve upstream attribution for the design, unchanged tests, reference ELF
  and deployment records. The independent implementation and harness are
  copyright (c) 2026 CellScript Grand Translation Programme contributors, [MIT](LICENSE).
* [CellScript](https://github.com/CellScript-Labs/CellScript/tree/1f465296582894c0269e890a6fd05c8f9fc1e1b8)
  supplies the compiler, independent artifact checker and CKB-VM cost
  observation modules at [compiler.rev](compiler.rev). Cargo resolves other
  dependencies via [Cargo.lock](Cargo.lock). External dependencies retain
  their own terms. The runner uses pinned checkouts directly.
* The [mainnet deployment record](https://github.com/utxostack/unique-cell/blob/beabe978910be29e89930e2ab75f43bd8daf47de/deloyments/mainnet/deloyments/2024-04-03-info.json)
  contains the exact reference ELF. The [migration](https://github.com/utxostack/unique-cell/blob/beabe978910be29e89930e2ab75f43bd8daf47de/deloyments/mainnet/migrations/2024-04-03-192842.json)
  and [generator example](https://github.com/utxostack/unique-cell/blob/beabe978910be29e89930e2ab75f43bd8daf47de/generator-example/src/index.ts)
  identify Data1 and output zero. Testnet has a different deployment.
  No live network access is required to inspect those records.

For maintenance, preserve both revision files, the complete history,
the deployment identity checks and the raw evidence before changing a
pin. Run the existing matrix on both sides of any revision change and
review each changed verdict, identity, verifier result and cost. Record
compiler issues in the [feedback register](CELLSCRIPT_FEEDBACK.md).
Access grants, transfers and network deployments require explicit agreement.
