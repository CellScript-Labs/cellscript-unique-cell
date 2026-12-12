// SPDX-License-Identifier: MIT
// Inspect both generated SDKs and the exact witness fields from the archived node run.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createHash} from 'node:crypto'

const json = path => JSON.parse(readFileSync(path))
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex')
const base = 'target/admission-review'
const publicBuild = json('docs/compiler.json')
const ledger = json(base + '/evidence.json')
const archived = json('research/admission/signed.json')
const ordinary = json(base + '/ordinary.json')
const independent = json(base + '/metadata.json')
assert.equal(publicBuild.source_sha256, sha('src/unique.cell'))
assert.equal(ledger.source_sha256, '0x' + publicBuild.source_sha256)
assert.equal(ledger.elf_sha256, '0x' + sha(base + '/unique.elf'))
assert.equal(ledger.signed_sha256, '0x' + sha('research/admission/signed.json'))
assert.notEqual(ledger.elf_sha256, '0x' + publicBuild.elf_sha256)
assert.deepEqual(ledger.effects, publicBuild.effects)
assert.deepEqual(ordinary.runtime.proof_plan, independent.runtime.proof_plan)
assert.equal(independent.metadata_schema_version, 80)
assert.equal(ledger.proof_records, independent.runtime.proof_plan.length)
for (const item of independent.runtime.proof_plan) {
  assert.ok(item.on_chain_checked && item.status === 'ckb-runtime' && item.codegen_coverage_status === 'covered')
}

for (const mode of ['developer', 'architect']) {
  const sdk = await import('../../' + base + '/' + mode + '-sdk/src/index.ts')
  assert.deepEqual(sdk.entryWitnessContracts.entries, [{kind: 'action', name: 'verify', params: []}])
  assert.equal(sdk.encodeEntryWitness('action', 'verify', []).length, 0)
  assert.throws(() => sdk.encodeEntryWitness('lock', 'verify', []), /no declared entry/)
  for (const step of ledger.steps) {
    const name = step.transaction
    const manifest = json(base + '/' + name + '-' + mode + '.json')
    const tx = archived.run.trials[name].creation.tx
    assert.equal(tx.witnesses.length, 1)
    const raw = Buffer.from(tx.witnesses[0].slice(2), 'hex')
    assert.equal(raw.length, 85)
    const slots = manifest.transaction.witnesses
    assert.equal(slots.length, 1)
    assert.deepEqual(Object.keys(slots[0]).sort(), ['lock', 'lock_bytes'])
    assert.equal(slots[0].lock_bytes, '0x' + raw.subarray(20).toString('hex'))
    assert.equal(step[mode].admitted, name !== 'original')
    if (step[mode].admitted) {
      const group = step[mode].materialized_group
      const head = name === 'mixed' ? 2 : 1
      assert.equal(group.code_cell_dep_index, head)
      assert.deepEqual(group.output_indexes, [{global_index: head, group_index: 0}])
      assert.equal(group.execution, 'not-executed')
      assert.equal(step[mode].assurance, mode === 'developer' ? 'compiled-source' : 'independent')
      assert.equal(step[mode].fee_shannons, 100_000_000)
      assert.deepEqual(step.developer.materialized_group, step.architect.materialized_group)
    }
  }
}
console.log('Both generated SDKs preserve the secp slot with zero Type entry bytes.')
