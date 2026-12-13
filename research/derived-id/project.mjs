// SPDX-License-Identifier: MIT
import { strict as assert } from "node:assert";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
const read = path => JSON.parse(readFileSync(path,"utf8"));
const write = (path, data) => writeFileSync(path,JSON.stringify(data,null,2)+"\n");
const run = (args,ok=true) => {
  const result = spawnSync(process.env.CELLC,args,{encoding:"utf8",maxBuffer:16*1024*1024});
  if((result.status===0)!==ok) throw Error(result.stderr+result.stdout.slice(0,1200));
  return result.stdout;
};
const {network,notice,physical:p,deployment,rejections}=read("signed.json");
const tx = notice.tx;
assert.equal(tx.outputs_data[0],"0x0100000000000000");
assert.equal(tx.inputs[0].previous_output.tx_hash,deployment.tx_hash);
assert.equal(tx.inputs[0].previous_output.index,"0x2");
assert.equal(tx.witnesses[0],"0x5500000010000000550000005500000041000000"+p.lock_bytes.slice(2));
assert.equal(Object.keys(rejections).length,5);
for(const r of Object.values(rejections)) assert.equal(r.rejection.matched_expected,true);
const point=op=>({...op,index:Number(op.index)});
const cell_deps=tx.cell_deps.map(d=>({...d,out_point:point(d.out_point)}));
const outputs=tx.outputs.map((o,i)=>({...o,capacity:Number(o.capacity),data:tx.outputs_data[i],cell_commitment:p.outputs[i]}));
const fund=deployment.tx.outputs[2];
const inputs=[{...fund,capacity:Number(fund.capacity),data:deployment.tx.outputs_data[2],cell_commitment:p.input,
  out_point:point(tx.inputs[0].previous_output),since:Number(tx.inputs[0].since)}];
const builder_assumption_evidence={};
const id="accept", artifact="accept.elf", metadata=artifact+".meta.json";
const meta=read(metadata);
const name=meta.actions[0].name;
assert.equal("0x"+meta.artifact_hash,outputs[1].type.code_hash);
assert.equal(outputs[0].type.code_hash,"0x2c8c11c985da60b0a330c61a85507416d6382c130ba67f0c47ab071e00aec628");
assert.equal(outputs[0].type.hash_type,"data1");
for(let i=0;i<2;i++) {
  assert.equal(cell_deps[i+1].out_point.tx_hash,deployment.tx_hash);
  assert.equal(cell_deps[i+1].out_point.index,i);
}
run(["gen-builder","--metadata",metadata,"--target","typescript","--action",name,"--output","accept-builder","--json"]);
const reader={artifact:id,claim:"observed"};
const manifest={
  schema:"cellscript-protocol-bundle-input-v1",network,
  artifacts:[{id,package_coordinate:"example/accept@1.0.0",lock_node_id:"accept@1.0.0|path:accept|env=default|features=default",
    entry:{kind:"action",name},script_role:"type",
    files:{artifact,metadata,source_map:artifact+".sourcemap.json",lowering_record:artifact+".lowering.json",
      builder_manifest:"accept-builder/cellscript-builder-manifest.json"},
    deployment:{network,artifact_hash:meta.artifact_hash,script:outputs[1].type,code_cell_dep:cell_deps[2]}}],
  transaction:{version:Number(tx.version),inputs,outputs,witnesses:[{lock:p.lock,lock_bytes:p.lock_bytes}],cell_deps,
    header_deps:tx.header_deps,fee_policy_hash:p.fee_policy_hash,change_policy_hash:p.change_policy_hash,builder_assumption_evidence},
  roles:[{artifact:id,name:reader.claim,location:"output",index:0,ownership:"shared-read",expected_type:outputs[0].type},
    {artifact:id,name:"reader",location:"output",index:1,ownership:"exclusive",expected_type:outputs[1].type}],
  cell_deps:[{artifact:id,name:"reader-code",index:2,cell_dep:cell_deps[2]}]
};
write("manifest.json",manifest);
const check=["protocol","bundle","check","manifest.json","--json"];
const report=JSON.parse(run(check));
assert.equal(report.status,"ok");
const reader_handle_hash=report.bundle.artifacts[0].exact_handle_hash;
assert.match(reader_handle_hash,/^[a-f0-9]{64}$/);
const producer={network,artifact_hash:outputs[0].type.code_hash.slice(2),script:outputs[0].type,code_cell_dep:cell_deps[1]};
const rule={name:"creation",role:reader,requirement:{kind:"derived-type-id",producer,reader_handle_hash,index:0,reader_index:1}};
function analyze(label, candidate, rules) {
  write("manifest.json",candidate);
  write(label+".json", rules);
  const path=label+"-analysis.json";
  run([...check,"--role-rules",label+".json","--output",path],false);
  const analysis=read(path);
  assert.equal(analysis.schema,"cellscript-role-analysis-v2");
  return analysis;
}
const analysis=analyze("rules",manifest,[rule]);
assert.deepEqual(analysis.conflicts,[]);
assert.deepEqual(analysis.unknown.map(x=>x.code),["RC302","RC302"]);
assert.equal(analysis.verdict,"unknown");
const fact=analysis.derived_type_ids.creation;
assert.equal(fact.identifier,outputs[0].type.args);
assert.equal(fact.script_hash,outputs[1].type.args);
assert.deepEqual(fact.code_cell_dep,cell_deps[1]);
assert.equal(fact.reader_handle_hash,reader_handle_hash);
for(const [label,code,alter] of [
  ["outpoint","RC210",m=>m.transaction.inputs[0].out_point.index++],
  ["since","RC210",m=>m.transaction.inputs[0].since++],
  ["duplicate","RC209",m=>m.transaction.outputs.push(m.transaction.outputs[0])],
  ["missing","RC209",m=>m.transaction.cell_deps[1].out_point.index++],
  ["substitute","RC208",m=>m.transaction.outputs[0].type.args="0x"+"00".repeat(20)],
  ["changed-reader","RC208",(_,r)=>r.requirement.reader_handle_hash="1".repeat(64)],
  ["domain","RC208",(_,r)=>r.requirement.producer.network.chain_id="different"],
  ["opaque","RC305",(_,r)=>r.requirement={kind:"produced",closed_role:"unproven",reader_handle_hash,
    producer_handle_hash:producer.artifact_hash,index:0,data:outputs[0].data}],
]) {
  const changed=structuredClone(manifest), requirement=structuredClone(rule);
  alter(changed,requirement);
  const result=analyze(label,changed,[requirement]);
  assert.deepEqual(result.derived_type_ids,{});
  assert.equal(result.verdict,code==="RC305"?"unknown":"conflict");
  assert.ok([...result.unknown,...result.conflicts].some(row=>row.code===code),label);
}
write("manifest.json",manifest);
console.log(JSON.stringify({tx:notice.tx_hash,cycles:Number(notice.cycles),result:fact.identifier,verdict:analysis.verdict}));
