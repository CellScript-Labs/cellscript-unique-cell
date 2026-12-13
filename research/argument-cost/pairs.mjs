import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read = name => JSON.parse(readFileSync(new URL(name, import.meta.url), 'utf8'));
const first = read('signed.json');
const second = read('repeat.json');
assert.equal(first.revision, second.revision);
assert.equal(first.binary_sha256, second.binary_sha256);
const wallet = trial => trial.run.deployment.tx.outputs[2].lock.args;
assert.notEqual(first.run.deployment.tx_hash, second.run.deployment.tx_hash);
assert.notEqual(wallet(first), wallet(second));
assert.deepEqual(first.run.deployment.tx.outputs_data, second.run.deployment.tx.outputs_data);
for (const trial of [first, second]) {
  assert.equal(trial.run.deployment.status.status, 'committed');
  for (const kind of ['original', 'cellscript', 'mixed']) {
    const {creation, rejections} = trial.run.trials[kind];
    assert.equal(creation.status.status, 'committed');
    assert.deepEqual(rejections.map(r => r.expected.error_code), kind === 'mixed' ? [-2, 6] : [-2, 6, 8, 4]);
    assert(rejections.every(r => r.matched_expected));
    console.log(kind, creation.tx_hash, Number(creation.cycles));
  }
}
