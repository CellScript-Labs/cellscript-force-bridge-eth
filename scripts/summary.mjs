// SPDX-License-Identifier: MIT
// Keep per-entry distributions separate. The extra Data2 burn is an
// explicitly selected profile for a distinct bridge asset namespace.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
const read = path => readFileSync(path,'utf8');
const raw = JSON.parse(read('target/results.json'));
const { entries, reference } = JSON.parse(read('target/compiler.json'));
const counts = paths => {
  const parts = paths.map(read);
  return {
    files: parts.length,
    bytes: parts.reduce((s,v) => s + Buffer.byteLength(v), 0),
    lines: parts.reduce((s,v) => s + v.split('\n').filter(line => line.trim()).length, 0),
  };
};
const names = ['eth-bridge-lockscript','eth-bridge-typescript','eth-light-client-typescript','simple-eth-bridge-typescript','eth-recipient-typescript'];
const rust = '.deps/upstream/ckb-contracts';
const native = ['lock','types','layout'].map(name => 'programs/'+name+'/src/main.cell');
native.push('programs/layout/src/checked.cell');
assert.equal(entries.unlock.trusted_verifier.adapter,'no-args-v1');
assert.equal(entries.unlock.trusted_verifier.code_hash,reference.unlock.data_hash);
const out = {
  cases: raw.paired.length,
  accepted: raw.paired.filter(r=>r.native.exit===0).length,
  rejected: raw.paired.filter(r=>r.native.exit!==0).length,
  exit_differences: raw.paired.filter(r=>r.native.exit!==r.reference.exit).length,
  source: {
    rust: counts(names.flatMap(n=>[
      rust+'/contracts/'+n+'/src/main.rs',
      ...['lib','actions','adapter'].map(file=>rust+'/lib/'+n+'-lib/src/'+file+'.rs'),
    ])),
    cellscript:counts(native)
  },
  entries:{}
};
assert.equal(out.cases,100);
assert.equal(out.accepted,37);
assert.equal(out.rejected,63);
for(const [name,entry] of Object.entries(entries)){
  assert.equal(entry.strict_issues,0);
  for(const check of ['binding','structural','lowering_record','typed_semantics']){
    assert.equal(entry.checker[check],'verified');
  }
  assert.ok(entry.effects.context_reads.length);
  assert.deepEqual(entry.effects.process_ops,name==='unlock'?['spawn','wait']:[]);
  assert.equal(entry.effects.context_reads.some(r=>r.access==='witness'),['unlock','bridge'].includes(name));
  assert.equal(entry.semantic_equivalence_claimed,false);
  const rows = raw.paired.filter(r=>r.entry===name);
  const accepted = rows.filter(r=>r.native.exit===0);
  const rejected = rows.filter(r=>r.native.exit!==0);
  const oracle = reference[name==='native_recipient'?'recipient':name];
  const cost = function(key){
    const max = field => Math.max(...rows.map(r=>r[key][field]));
    const totals = group=>group.reduce((s,r)=>s+r[key].cycles,0);
    return {
      accepted_cycles:totals(accepted),
      rejected_cycles:totals(rejected),
      max_vm_stack:max('max_vm_stack'),
      max_sum_vm_touched:max('sum_vm_touched'),
      max_parent_stack:max('parent_stack'),
      max_parent_touched:max('parent_touched'),
    };
  };
  const proof = name==='unlock'?oracle.bytes:0;
  out.entries[name]={
    accepted:accepted.length,rejected:rejected.length,
    proof_records:entry.proof_records,context_reads:entry.effects.context_reads.length,
    rust:{bytes:oracle.bytes,occupied_ckb:oracle.bytes+41,...cost('reference')},
    rust_data2:cost('rust_data2'),
    native:{bytes:entry.elf_bytes,occupied_ckb:entry.elf_bytes+41,
      additional_proof_ckb:proof?proof+41:0,...cost('native')}
  };
}
for(const row of raw.paired){
  assert.equal(row.reference.exit===0,row.native.exit===0);
  assert.equal(row.reference.exit,row.rust_data2.exit);
  assert.equal(row.reference.witness_sha256,row.native.witness_sha256);
  if(row.entry==='unlock' && row.native.exit===0){
    assert.equal(row.native.vms,row.case.startsWith('manage')?1:2);
  }
}
writeFileSync('target/metrics.json',JSON.stringify(out,null,2)+'\n');
