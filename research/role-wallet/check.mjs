// SPDX-License-Identifier: MIT
// Cross-check ordinary wallet authorization separately from Type results.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {resolve} from 'node:path'
import {pathToFileURL} from 'node:url'

const name = process.argv[2]
const shared = name === 'shared-witness'
assert(shared || name === 'derived-id')
const read = file => readFileSync(file,'utf8').trim()
const bytes = hex => Buffer.from(hex.slice(2),'hex')
const hex = b => '0x'+Buffer.from(b).toString('hex')
const saved = JSON.parse(read('signed.json'))
const cases = {notice:saved.notice, ...saved.rejections}
if (!shared) cases.unconstrained_data = saved.unconstrained_data
const rows = read('wallet.jsonl').split('\n').map(line=>JSON.parse(line))
assert.equal(rows.length, shared ? 9 : 7)
assert.deepEqual(rows.map(r=>r.case).sort(), Object.keys(cases).sort())
assert.equal(new Set(rows.map(r=>r.digest)).size,rows.length)
const contracts = shared ? ['notice','accept'] : ['accept']
const reviews = []
for (const contract of contracts) {
  for (const mode of ['compiled','independent']) {
    const root = resolve('wallet-'+contract+'-'+mode)
    const manifest = JSON.parse(read(root+'/cellscript-builder-manifest.json'))
    assert.equal(Boolean(manifest.verified_bundle_id),mode==='independent')
    const {reviewResolvedLockMessage} = await import(pathToFileURL(root+'/src/index.ts'))
    const results = {}
    for (const row of rows) {
      const {tx} = cases[row.case]
      const packed = bytes(row.packed)
      const lock = bytes(row.lock_hash)
      const cell = {out_point:bytes(row.out_point),output:bytes(row.output),data:bytes(row.data)}
      const review = (value, prev=cell, hash=lock) => reviewResolvedLockMessage(value,[prev],hash,{kind:'secp-sighash'})
      const checked = review(packed)
      results[row.case] = checked
      assert.equal(hex(checked.digest),row.digest)
      const {coverage} = checked
      assert.deepEqual(coverage.group_inputs,[0])
      assert.equal(coverage.witness_count,tx.witnesses.length)
      assert.deepEqual(coverage.omitted_slots,[])
      assert.deepEqual(coverage.absent_group_slots,[])
      const expected = [['transaction-hash','none',32],['group-head','u64-le',85]]
      if (shared) expected.push(['extra','u64-le',bytes(tx.witnesses[1]).length])
      assert.deepEqual(coverage.updates.map(u=>[u.source.kind,u.frame,u.bytes]),expected)
      assert.deepEqual(coverage.updates[1].source,{kind:'group-head',slot:0,zero_offset:20,zero_bytes:65})
      // Compare every serialized witness with the signed node receipt.
      const table = packed.readUInt32LE(8)
      const start = i => table+packed.readUInt32LE(table+4+i*4)+4
      for (let i=0;i<tx.witnesses.length;i++) {
        const position = start(i)
        const length = packed.readUInt32LE(position-4)
        assert.equal(hex(packed.subarray(position,position+length)),tx.witnesses[i])
      }
      const changed = Buffer.from(packed)
      changed[start(0)+20] ^= 1
      assert.deepEqual(review(changed).digest,checked.digest)
      const other = Buffer.from(cell.out_point)
      other[0] ^= 1
      assert.throws(()=>review(packed,{...cell,out_point:other}))
      const wrong = Buffer.from(lock)
      wrong[0] ^= 1
      assert.throws(()=>review(packed,cell,wrong))
      if (shared) {
        assert.deepEqual(coverage.updates[2].source,{kind:'extra',slot:1})
        for (const delta of [0,4]) {
          const edit = Buffer.from(packed)
          edit[start(1)+delta] ^= 1
          const newReview = review(edit)
          assert.notDeepEqual(newReview.digest,checked.digest)
          assert.notEqual(newReview.descriptor,checked.descriptor)
        }
      }
    }
    if (shared) {
      for (const key of ['header','sequence','length']) {
        const original = results.notice.coverage.updates
        const updated = results[key].coverage.updates
        assert.deepEqual(original.slice(0,2),updated.slice(0,2))
        assert.notDeepEqual(original[2],updated[2])
      }
    }
    reviews.push(results)
  }
}
for (const review of reviews.slice(1)) assert.deepEqual(review,reviews[0])
console.log(name,rows.length,'signed transactions in',reviews.length,'generated SDKs, all Rust signature digests matched')
