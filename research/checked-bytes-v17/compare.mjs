// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const dir = process.argv[2]
const read = name => JSON.parse(readFileSync(join(dir, name + '.json')))
const builds = read('admission')
assert.equal(builds.length, 24)
const summaries = {}
const increases = []
function compare(series, entry, label, left, right) {
  const id = [series, entry, label].join('/')
  for (const key of ['exit', 'vms', 'bytes', 'witness_sha256']) {
    assert.equal(left[key], right[key], id + '/' + key)
  }
  const commitsLight = series === 'data2' && entry === 'unlock' && !['mixed', 'managed_mixed'].includes(label)
  if (!commitsLight) assert.equal(left.args_sha256, right.args_sha256, id + '/args_sha256')
  assert.equal(left.total === null, right.total === null)
  const totals = summaries[series][entry] ??= { cases: 0, cycles: [0, 0], instructions: [0, 0], ecalls: [0, 0] }
  totals.cases++
  for (const [index, side] of ['before', 'after'].entries()) {
    const row = [left, right][index]
    if (commitsLight) {
      const light = builds.filter(b => b.name === 'light' && b.side === side)
      assert.equal(light.length, 2)
      for (const image of light) {
        assert.deepEqual(row.light_binding, { elf: image.elf, expected_args: row.args_sha256 }, id + '/light')
      }
    } else {
      assert.equal(row.light_binding, null, id + '/light')
    }
    const artifacts = builds.filter(b => b.name === entry && b.side === side)
    assert.deepEqual(artifacts.map(b => b.mode), ['compiled', 'independent'])
    assert.equal(row.processes.length, row.vms)
    const parent = row.processes[0]
    for (const item of artifacts) {
      assert.equal(item.elf, parent.sha256)
      assert.equal(item.bytes, row.elf_bytes)
    }
    totals.cycles[index] += row.cycles
    totals.instructions[index] += parent.instructions
    totals.ecalls[index] += parent.ecalls
  }
  if (series !== 'fixed') return
  for (const key of ['packed', 'inputs', 'script_hash']) {
    assert.ok(left[key]?.length > 0, id + '/' + key)
    assert.deepEqual(left[key], right[key], id + '/' + key)
  }
  assert.deepEqual(left.processes.slice(1), right.processes.slice(1), id + '/verifier')
  for (const key of ['cycles', 'elf_bytes', 'max_vm_stack', 'parent_stack', 'parent_touched', 'sum_vm_touched']) {
    if (right[key] > left[key]) increases.push({ id, key, before: left[key], after: right[key] })
  }
  const [a, b] = [left.processes[0], right.processes[0]]
  for (const key of ['cycles', 'instructions', 'ecalls']) {
    if (b[key] > a[key]) increases.push({ id, key: 'parent-' + key, before: a[key], after: b[key] })
  }
}
for (const series of ['data2', 'fixed']) {
  summaries[series] = {}
  const a = read(series + '-before')
  const b = read(series + '-after')
  for (const results of [a, b]) {
    assert.equal(results.paired.length, 100)
    assert.equal(new Set(results.paired.map(r => r.entry + '/' + r.case)).size, 100)
    assert.equal(results.paired.filter(r => r.native.exit === 0).length, 37)
    assert.equal(results.missing_verifier.exit, 5)
    assert.equal(results.missing_verifier.vms, 1)
  }
  for (const [index, row] of a.paired.entries()) {
    const other = b.paired[index]
    for (const key of ['entry', 'case', 'reference', 'rust_data2']) assert.deepEqual(row[key], other[key])
    compare(series, row.entry, row.case, row.native, other.native)
  }
  compare(series, 'unlock', 'missing_verifier', a.missing_verifier, b.missing_verifier)
}
writeFileSync(join(dir, 'cost.json'), JSON.stringify({ summaries, increases }, null, 2) + '\n')
console.log(summaries)
assert.equal(increases.length, 0, 'Review per-case costs before adopting the new layout')
