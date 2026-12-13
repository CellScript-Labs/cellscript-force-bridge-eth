// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';

const {pairs,missing}=JSON.parse(readFileSync('target/measurements.json'));
for(const {entry,case:label,before,after} of [...pairs,missing]){
  for(const key of ['exit','vms','args_sha256','witness_sha256','bytes']){
    assert.equal(after[key],before[key], [entry,label,key].join('/'));
  }
  for(const metric of ['cycles','instructions','elf_bytes','max_vm_stack','parent_stack','parent_touched','sum_vm_touched','total']){
    assert.equal(before[metric]===null,after[metric]===null);
    assert(after[metric]<=before[metric], [entry,label,metric].join('/'));
  }
}
console.log('Verified per-case budgets for 100 pairs and the absent verifier.');
