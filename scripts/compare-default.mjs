// SPDX-License-Identifier: MIT
// Compare complete paired ledgers. No historical package is loaded by cellc.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'

const previous = '565bc685a34027bdb69127c5aacd279d39fdaa22'
function study(commit) {
  const read = file => commit ? execFileSync('git',['show',commit+':'+file],{encoding:'utf8'}) :
    readFileSync(file,'utf8')
  const json = name => JSON.parse(read('docs/'+name+'.json'))
  const compiler = read('compiler.rev').trim()
  const {entries,reference} = json('compiler')
  for (const e of Object.values(entries)) assert.equal(e.compiler,compiler)
  const {paired,missing_verifier} = json('results')
  const index = new Map(paired.map(r=>[r.entry+'/'+r.case,r]))
  assert.equal(index.size,100)
  assert.equal(index.size,paired.length)
  return {compiler,reference,entries,index,missing_verifier}
}
const old = study(previous), current = study()
assert.deepEqual(current.reference,old.reference)
assert.equal(old.entries.unlock.trusted_verifier.adapter,'no-args-v1')
assert.equal(current.entries.unlock.trusted_verifier.adapter,'no-args-v1')
assert.equal(current.entries.unlock.trusted_verifier.code_hash,old.entries.unlock.trusted_verifier.code_hash)
assert.equal(current.missing_verifier.exit,old.missing_verifier.exit)
assert.notEqual(current.missing_verifier.exit,0)
function costs(study,name) {
  const rows = [...study.index.values()].filter(r=>r.entry===name).map(r=>r.native)
  const peak = key => Math.max(...rows.map(r=>r[key]))
  return {elf:study.entries[name].elf_bytes,
    totalGroupCycles:rows.reduce((s,r)=>s+r.cycles,0), stack:peak('max_vm_stack'), touched:peak('sum_vm_touched')}
}
const entries = {}
let correctedExits = 0
for (const name of Object.keys(current.entries)) {
  entries[name]={before:costs(old,name),after:costs(current,name),cases:0,changedArgs:0}
}
for (const [id, row] of current.index) {
  const baseline = old.index.get(id)
  assert.deepEqual(row.reference,baseline.reference,id)
  assert.deepEqual(row.rust_data2,baseline.rust_data2,id)
  for (const key of ['witness_sha256','vms','bytes']) {
    assert.equal(row.native[key],baseline.native[key],id+' '+key)
  }
  assert.equal(row.native.exit, row.reference.exit, id+' numeric exit')
  assert.equal(row.native.exit === 0, baseline.native.exit === 0, id+' verdict')
  if (row.native.exit !== baseline.native.exit) correctedExits++
  const entry = entries[row.entry]
  entry.cases++
  // These Lock arguments include a concrete Light Script hash. Only the
  // two mixed cases retain the old Rust Light deployment.
  const lightChanged = row.entry==='unlock' && !['mixed','managed_mixed'].includes(row.case)
  const changed = row.native.args_sha256 !== baseline.native.args_sha256
  assert.equal(changed,lightChanged,id+' unexpected Script args change')
  if (changed) entry.changedArgs++
}
assert.equal(correctedExits,63)
const report = {previous,correctedExits,from:old.compiler,to:current.compiler,entries}
process.stdout.write(JSON.stringify(report,null,2)+'\n')
