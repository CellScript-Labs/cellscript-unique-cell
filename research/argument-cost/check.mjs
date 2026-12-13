import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';

const read = file => JSON.parse(readFileSync(file, 'utf8'));
const sha = data => createHash('sha256').update(data).digest('hex');
const rows = read('target/authoring.json');
assert.equal(rows.length, 54);
assert.equal(new Set(rows.map(r => r.case)).size, rows.length);
const expected = {
  manual: [12968, '58dce610a57da9e8137f90ca5a0a3347e5f9f0cd382e4dc982bd309e5b9c499f'],
  checked: [12952, '13c5f99dae990310426436e0cf9924e7f58ce1c6ff75e6b1f38277c4a0296e9a'],
};
let effects;
for (const variant of ['manual', 'checked']) {
  const [bytes, digest] = expected[variant];
  for (const mode of ['compiled', 'independent']) {
    const elf = readFileSync(variant + '/' + mode + '.elf');
    assert.equal(elf.length, bytes);
    assert.equal(sha(elf), digest);
    const meta = read(variant + '/' + mode + '.elf.meta.json');
    const sdk = read(variant + '/' + mode + '/cellscript-builder-manifest.json');
    assert.equal(meta.metadata_schema_version, 81);
    assert.equal(meta.public_interface.version, 9);
    assert.equal(meta.runtime.proof_plan_soundness.status, 'passed');
    assert.equal(meta.runtime.proof_plan_soundness.issue_count, 0);
    assert.equal(meta.runtime.proof_plan.length, 19);
    assert.deepEqual(meta.runtime.fail_closed_runtime_features, []);
    assert.equal(sdk.artifact_hash, meta.artifact_hash);
    assert.equal(sdk.verified_bundle_id, meta.verified_artifact.verified_bundle_id ?? null);
    if (mode === 'independent') assert.match(sdk.verified_bundle_id, /^[a-f0-9]{64}$/);
    else assert.equal(sdk.verified_bundle_id, null);
    const select = data => {
      const entries = data.actions.filter(entry => entry.name === 'verify');
      assert.equal(entries.length, 1);
      return entries[0];
    };
    const entry = select(meta);
    assert.ok(entry.effects);
    effects ??= entry.effects;
    assert.deepEqual(entry.effects, effects);
    assert.deepEqual(select(sdk).runtime_accesses, entry.ckb_runtime_accesses);
  }
  console.log(variant, bytes, digest);
}

for (const row of rows) {
  const {before, after} = row;
  assert.equal(before.exit, after.exit, row.case);
  assert.equal(before.touched_bytes, after.touched_bytes);
  assert.equal(after.exit, row.upstream.exit);
  assert.notEqual(before.script_hash, after.script_hash);
  assert.equal(row.fixed_before.tx_sha256, row.fixed_after.tx_sha256);
  assert.equal(row.fixed_before.script_hash, row.fixed_after.script_hash);
  for (const metric of ['exit', 'group_cycles', 'instructions', 'stack_bytes', 'touched_bytes']) {
    assert.equal(row.fixed_before[metric], before[metric]);
    assert.equal(row.fixed_after[metric], after[metric]);
  }
  assert.ok(after.group_cycles < before.group_cycles);
  assert.ok(after.instructions <= before.instructions);
  assert.ok(after.stack_bytes < before.stack_bytes);
}
for (const side of ['before', 'after', 'fixed_before', 'fixed_after', 'upstream']) {
  const sum = key => rows.reduce((n, r) => n + r[side][key], 0);
  const max = key => Math.max(...rows.map(r => r[side][key]));
  console.log(side, rows.length, sum('group_cycles'), sum('instructions'), max('stack_bytes'), max('touched_bytes'));
}
