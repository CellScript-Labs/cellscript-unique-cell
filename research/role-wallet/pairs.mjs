// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const read = file => JSON.parse(readFileSync(file, 'utf8'))
for (const name of ['derived-id','shared-witness']) {
  const first = read(name+'/signed.json')
  const second = read('repeat/'+name+'/signed.json')
  assert.deepEqual(first.network,second.network)
  assert.equal(first.binary_sha256,second.binary_sha256)
  assert.equal(first.revision,readFileSync('../../node/ckb.rev','utf8').trim())
  assert.equal(first.revision,second.revision)
  assert.notEqual(first.deployment.tx_hash,second.deployment.tx_hash)
  assert.notEqual(first.deployment.tx.outputs[2].lock.args,second.deployment.tx.outputs[2].lock.args)
  assert.notEqual(first.notice.tx_hash,second.notice.tx_hash)
  assert.deepEqual(first.notice.tx.outputs.map(o=>o.type.code_hash),second.notice.tx.outputs.map(o=>o.type.code_hash))
  assert.deepEqual(Object.keys(first.rejections).sort(),Object.keys(second.rejections).sort())
  for (const trial of [first,second]) {
    assert.equal(trial.notice.status.status,'committed')
    assert.equal(trial.deployment.status.status,'committed')
  }
}
console.log('Distinct signing keys and deployments, matching Type programs and control sets')
