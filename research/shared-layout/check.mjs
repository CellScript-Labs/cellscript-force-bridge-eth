// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
const read=arm=>JSON.parse(readFileSync('target/'+arm+'.json','utf8'));
const before=read('before'), after=read('after');
const pairs=[];
assert.equal(before.paired.length,100);
assert.equal(after.paired.length,100);
for(const [index,a] of before.paired.entries()) {
  const b=after.paired[index];
  for(const key of ['entry','case','reference','rust_data2'])assert.deepEqual(a[key],b[key],a.entry+'/'+a.case+'/'+key);
  for(const key of ['exit','vms','bytes','args_sha256','witness_sha256']){
    assert.equal(a.native[key],b.native[key],a.entry+'/'+a.case+'/'+key);
  }
  assert.equal(a.native.total!==null,b.native.total!==null);
  const same=['light','simple'].includes(a.entry);
  assert.equal(a.native.tx_sha256===b.native.tx_sha256,same);
  assert.equal(a.native.elf_sha256===b.native.elf_sha256,same);
  pairs.push({entry:a.entry,case:a.case,reference:a.reference,rust_data2:a.rust_data2,before:a.native,after:b.native});
}
assert.equal(pairs.filter(row=>row.after.exit===0).length,37);
const missing={before:before.missing_verifier,after:after.missing_verifier};
for(const arm of Object.values(missing)){
  assert.equal(arm.exit,5);
  assert.equal(arm.vms,1);
}
writeFileSync('target/measurements.json',JSON.stringify({pairs,missing},null,2)+'\n');
console.log('Matched all 100 paired exits and the missing verifier control.');
