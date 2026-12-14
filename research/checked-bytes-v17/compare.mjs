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
const counters = []
const images = new Set()
const entries = ['unlock', 'bridge', 'light', 'simple', 'recipient', 'native_recipient']
for (const entry of entries) {
  const [control, candidate] = ['before', 'after'].map(side => {
    const pair = builds.filter(b => b.name === entry && b.side === side)
    assert.deepEqual(pair.map(b => b.mode), ['compiled', 'independent'])
    assert.equal(pair[0].elf, pair[1].elf)
    assert.equal(pair[0].bytes, pair[1].bytes)
    assert.ok(Number.isSafeInteger(pair[0].bytes) && pair[0].bytes > 0)
    return pair[0]
  })
  const key = control.elf + '/' + candidate.elf
  if (!images.has(key) && candidate.bytes > control.bytes) {
    increases.push({ id: 'image/' + entry, key: 'elf_bytes', before: control.bytes, after: candidate.bytes })
  }
  images.add(key)
}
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
    for (const process of row.processes) {
      for (const key of ['cycles', 'instructions', 'ecalls', 'stack', 'touched']) {
        assert.ok(Number.isSafeInteger(process[key]) && process[key] >= 0, id + '/' + key)
      }
      assert.equal(Object.values(process.syscalls).reduce((n, count) => n + count, 0), process.ecalls)
    }
    assert.ok(Number.isSafeInteger(row.cycles) && row.cycles > 0)
    if (row.total !== null) assert.ok(Number.isSafeInteger(row.total) && row.total >= row.cycles)
    assert.equal(row.parent_stack, parent.stack)
    assert.equal(row.parent_touched, parent.touched)
    assert.equal(row.max_vm_stack, Math.max(...row.processes.map(p => p.stack)))
    assert.equal(row.sum_vm_touched, row.processes.reduce((sum, p) => sum + p.touched, 0))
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
  // Child observations are identical. Check the parent even when the child's
  // larger stack would hide its growth in the maximum over VMs.
  for (const key of ['cycles', 'parent_stack', 'parent_touched']) {
    if (right[key] > left[key]) increases.push({ id, key, before: left[key], after: right[key] })
  }
  if (left.total !== null && right.total > left.total && right.total - left.total !== right.cycles - left.cycles) {
    increases.push({ id, key: 'total', before: left.total, after: right.total })
  }
  const [a, b] = [left.processes[0], right.processes[0]]
  for (const key of ['cycles', 'instructions', 'ecalls']) {
    if (b[key] > a[key]) counters.push({ id, key: 'parent-' + key, before: a[key], after: b[key] })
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
writeFileSync(join(dir, 'cost.json'), JSON.stringify({ summaries, increases, counters }, null, 2) + '\n')
console.log(summaries)
assert.equal(increases.length, 0, 'Review per-case costs before adopting the new layout')
