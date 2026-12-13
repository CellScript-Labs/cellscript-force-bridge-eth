// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {execFileSync} from 'node:child_process';
import {readFileSync, mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
const run=(...args)=>execFileSync(process.env.CELLC,args,{stdio:'inherit'});
const read=path=>JSON.parse(readFileSync(path,'utf8'));
const entries=read('research/authoring-v16/entries.json');
for(const {kind,name,path,after} of entries){
  const checks=[];
  for(const arm of ['before','after']){
    const file=resolve('target',arm,name+'.elf');
    mkdirSync('target/'+arm,{recursive:true});
    const source=arm==='before'?'research/authoring-v16/source/'+path:'target/'+path;
    run('./'+source,'--entry-'+kind,name,'--target','riscv64-elf','--target-profile','ckb','--artifact-assurance','independent','-o',file);
    run('verify-artifact',file);
    const meta=read(file+'.meta.json');
    assert.equal(meta.runtime.proof_plan_soundness.issue_count,0);
    assert.deepEqual(meta.runtime.fail_closed_runtime_features??[],[]);
    const bytes=readFileSync(file);
    const sha=createHash('sha256').update(bytes).digest('hex');
    if(arm==='before')assert.equal(sha,after.sha);
    console.log('RECORD',name,arm,meta.runtime.proof_plan.length,bytes.length,sha);
    checks.push({facts:meta[kind+'s'].find(e=>e.name===name).effects,verifiers:meta.runtime.trusted_external_verifiers});
  }
  assert.deepEqual(...checks);
}
