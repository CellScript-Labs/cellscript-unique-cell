// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const scene = process.argv[2]
assert.ok(['derived-id', 'shared-witness'].includes(scene))
const native = scene === 'shared-witness'
const read = path => JSON.parse(readFileSync(path))
const { notice } = read('signed.json')
const replay = read('reads.json')
const analysis = read(native ? 'analysis.json' : 'rules-analysis.json')
const bundle = analysis.bundle.bundle
const tx = bundle.transaction
const output = notice.tx.outputs_data[0]
assert.equal(replay.schema, 'unique-cell-result-reads-v1')
assert.equal(replay.transaction, notice.tx_hash)
assert.equal(replay.reader_sha256, createHash('sha256').update(readFileSync('accept.elf')).digest('hex'))
assert.ok(replay.cycles > 0)
assert.equal(analysis.schema, 'cellscript-role-analysis-v3')
assert.equal(analysis.verdict, 'unknown')
assert.deepEqual(analysis.conflicts, [])
assert.deepEqual(analysis.unknown.map(row => row.code), Array(native ? 1 : 2).fill('RC302'))
assert.equal(tx.outputs[0].data, output)
for (const i of [0, 1]) {
  assert.deepEqual(tx.outputs[i].type, notice.tx.outputs[i].type)
  const dep = notice.tx.cell_deps[i + 1]
  assert.equal(tx.cell_deps[i + 1].out_point.tx_hash, dep.out_point.tx_hash)
  assert.equal(tx.cell_deps[i + 1].out_point.index, Number(dep.out_point.index))
}

function loads (kind, index) {
  return replay.loads.filter(load => load.kind === kind && load.index === index)
}

// A field presence probe or an empty size query is insufficient.
function complete (kind, index, expected) {
  assert.ok(loads(kind, index).some(load => load.offset === 0 && load.bytes === expected &&
    load.remaining === (expected.length - 2) / 2 && load.requested >= load.remaining), kind + ' at ' + index)
}
complete('type-hash', 0, replay.producer)
complete('type-hash', 1, replay.reader)

const suppressed = name => {
  const result = read(name + '.json')
  assert.equal(result.schema, analysis.schema)
  assert.deepEqual(result.produced, {})
  assert.deepEqual(result.derived_type_ids, {})
}

if (native) {
  assert.deepEqual(analysis.derived_type_ids, {})
  assert.deepEqual(Object.keys(analysis.produced), ['notice'])
  const result = analysis.produced.notice
  assert.equal(result.index, 0)
  assert.equal(result.closed_role, 'notice')
  assert.equal(result.data_bytes, 8)
  assert.equal(result.data_hash, replay.data_hash)
  complete('data', result.index, output)
  const [closed] = bundle.closed_roles
  assert.deepEqual(result.schema_identity, closed.schema_identity)
  for (const [side, participant, i] of [['producer', closed.provider, 1], ['reader', closed.consumers[0], 2]]) {
    const fact = result[side]
    assert.equal(fact.script_hash, replay[side])
    assert.deepEqual(fact.role, { artifact: participant.artifact, claim: participant.claim })
    assert.equal(fact.exact_handle_hash, participant.exact_handle_hash)
    assert.equal(fact.cell_dep_index, i)
    assert.deepEqual(tx.cell_deps[i], participant.deployment.code_cell_dep)
    const metadata = read(participant.artifact + '.elf.meta.json')
    const action = metadata.actions.find(action => action.name === participant.entry.name)
    const access = action.ckb_runtime_accesses[fact.access_index]
    assert.equal(access.provenance.source.resolved_source, 'Output')
    assert.equal(access.provenance.index.value, 0)
    if (side === 'producer') {
      assert.equal(access.operation, 'create')
    } else {
      assert.equal(access.syscall, 'LOAD_CELL_DATA')
      assert.equal(access.provenance.range.offset.value, 0)
      assert.equal(access.provenance.range.length.value, 8)
    }
  }
  suppressed('mismatch')
  for (const label of ['version', 'counter', 'header', 'size', 'writer', 'slot', 'different-deployment', 'exclusive']) {
    suppressed(label + '-analysis')
  }
} else {
  assert.deepEqual(analysis.produced, {})
  const fact = analysis.derived_type_ids.creation
  assert.equal(fact.script_hash, replay.producer)
  assert.equal(fact.identifier, notice.tx.outputs[0].type.args)
  const expected = Buffer.from(fact.script_hash.slice(2), 'hex')
  const script = Buffer.from(replay.reader_type.slice(2), 'hex')
  const start = script.readUInt32LE(12) + 4
  assert.equal(script.readUInt32LE(start - 4), expected.length)
  assert.deepEqual(script.subarray(start), expected)
  assert.ok(loads('type', 1).some(load => {
    const from = start - load.offset
    const bytes = Buffer.from(load.bytes.slice(2), 'hex')
    return from >= 0 && bytes.subarray(from, from + expected.length).equals(expected)
  }), 'reader must load the complete producer hash in its own arguments')
  for (const label of ['outpoint', 'since', 'duplicate', 'missing', 'substitute', 'changed-reader', 'domain', 'opaque']) {
    suppressed(label + '-analysis')
  }
}
console.log(JSON.stringify({ scene, transaction: replay.transaction, packed: replay.packed_hash, readerCycles: replay.cycles }))
