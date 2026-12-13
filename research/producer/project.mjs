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
assert.equal(tx.outputs[0].type.args,"0x6e6f746963652f7631");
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
let schema_identity;
const artifacts=["notice","accept"].map((id,i)=>{
  const artifact=id+".elf";
  const metadata=artifact+".meta.json";
  const meta=read(metadata);
  const name=meta.actions[0].name;
  assert.equal("0x"+meta.artifact_hash,outputs[i].type.code_hash);
  assert.equal(cell_deps[i+1].out_point.tx_hash,deployment.tx_hash);
  assert.equal(cell_deps[i+1].out_point.index,i);
  const schema_hash=meta.molecule_schema_manifest.entries.find(e=>e.type_name==="Notice").schema_hash;
  if(schema_identity)assert.equal(schema_identity.schema_hash,schema_hash);
  schema_identity={type_name:"Notice",schema_hash};
  run(["gen-builder","--metadata",metadata,"--target","typescript","--action",name,"--output",id+"-builder","--json"]);
  for(const {assumption_id,kind,origin,feature,proof_plan_status} of meta.runtime.builder_assumptions??[]) {
    assert.equal(kind,"capacity_policy");
    builder_assumption_evidence[assumption_id]={assumption_id,kind,origin,feature,proof_plan_status,
      evidence:{outputs:outputs.map(({capacity},index)=>({index,capacity})),
        tx_size_bytes:p.tx_size_bytes,occupied_capacity_shannons:p.occupied_capacity_shannons,under_capacity_output_indexes:[]}};
  }
  return {id,package_coordinate:"example/"+id+"@1.0.0",lock_node_id:id+"@1.0.0|path:"+id+"|env=default|features=default",
    entry:{kind:"action",name},script_role:"type",
    files:{artifact,metadata,source_map:artifact+".sourcemap.json",lowering_record:artifact+".lowering.json",builder_manifest:id+"-builder/cellscript-builder-manifest.json"},
    deployment:{network,artifact_hash:meta.artifact_hash,script:outputs[i].type,code_cell_dep:cell_deps[i+1]}};
});
const provider={artifact:"notice",claim:"published"}, reader={artifact:"accept",claim:"observed"};
const manifest={schema:"cellscript-protocol-bundle-input-v1",network,artifacts,
 transaction:{version:Number(tx.version),inputs,outputs,witnesses:[{lock:p.lock,lock_bytes:p.lock_bytes}],cell_deps,
   header_deps:tx.header_deps,fee_policy_hash:p.fee_policy_hash,change_policy_hash:p.change_policy_hash,builder_assumption_evidence},
 roles:[{artifact:"notice",name:provider.claim,location:"output",index:0,ownership:"exclusive",resource_identity:"Notice",expected_type:outputs[0].type},
   {artifact:"accept",name:reader.claim,location:"output",index:0,ownership:"shared-read",resource_identity:"Notice",expected_type:outputs[0].type},
   {artifact:"accept",name:"reader",location:"output",index:1,ownership:"exclusive",expected_type:outputs[1].type}],
 closed_roles:[{schema:"cellscript-protocol-closed-role-v1",role_id:"notice",kind:"cell",schema_identity,provider,consumers:[reader],correspondence:"exact-physical-binding"}],
 cell_deps:artifacts.map(({id},i)=>({artifact:id,name:id+"-code",index:i+1,cell_dep:cell_deps[i+1]}))};
write("manifest.json",manifest);
const check=["protocol","bundle","check","manifest.json","--json"];
const report=JSON.parse(run(check));
assert.equal(report.status,"ok");
const closed=report.bundle.closed_roles[0];
const proof={name:"notice",role:reader,requirement:{kind:"produced",closed_role:"notice",
  reader_handle_hash:closed.consumers[0].exact_handle_hash,producer_handle_hash:closed.provider.exact_handle_hash,index:0,data:"0x0100000000000000"}};
const rules=[proof,{name:"alias",role:reader,requirement:{kind:"alias",other:provider}}];
write("rules.json",rules);
run([...check,"--role-rules","rules.json","--output","analysis.json"],false);
const analysis=read("analysis.json");
assert.deepEqual(analysis.conflicts,[]);
assert.deepEqual(analysis.unknown.map(x=>x.code),["RC302"]);
assert.equal(analysis.unknown[0].key,"input[0].lock");
assert.equal(analysis.verdict,"unknown");
proof.requirement.data="0x0200000000000000";
write("stale.json",rules);
run([...check,"--role-rules","stale.json","--output","mismatch.json"],false);
const mismatch=read("mismatch.json");
assert.equal(mismatch.verdict,"conflict");
assert.deepEqual(mismatch.conflicts.map(x=>x.code),["RC210"]);
console.log(JSON.stringify({tx:notice.tx_hash,bundle:report.bundle_hash,cycles:Number(notice.cycles),verdict:analysis.verdict}));
