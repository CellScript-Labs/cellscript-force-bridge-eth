// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const [dir, child] = process.argv.slice(2)
const program = readFileSync(child)
const summaries = new Map()

// Locate the first Bytes in the measured transaction independently of
// the second execution and its Rust witness selector.
function firstWitness (packed) {
  const tx = Buffer.from(packed, 'hex')
  const word = i => tx.readUInt32LE(i)
  assert.equal(word(0), tx.length)
  assert.equal(word(4), 12)
  const vector = word(8)
  assert.equal(word(vector), tx.length - vector)
  const first = word(vector + 4)
  assert.ok(first >= 8 && first % 4 === 0)
  const start = vector + first
  const end = first === 8 ? tx.length : vector + word(vector + 8)
  assert.ok(start + 4 <= end && end <= tx.length)
  assert.equal(word(start), end - start - 4)
  return tx.subarray(start + 4, end)
}

function reviewWitness (sdk, measured, row) {
  const bytes = firstWitness(measured.packed)
  for (const owner of ['raw', 'lock', 'entry', 'output_type']) {
    const field = sdk.boundedWitness([bytes], 0, { owner, maximum: 65536 })
    const expected = row.witness[owner]
    if (!field.ok) {
      assert.deepEqual(expected, { error: field.error.name })
      assert.notEqual(owner, 'raw')
      if (row.case === 'manage_short') assert.equal(field.error.name, 'witness-malformed')
      else {
        assert.ok(owner === 'entry' || owner === 'output_type')
        assert.notEqual(row.case, 'optional')
        assert.equal(field.error.name, 'witness-field-absent')
      }
      continue
    }
    const { offset, bytes: payload } = field
    assert.equal(field.slot, 0)
    assert.deepEqual(expected, { offset, length: payload.length, sha256: createHash('sha256').update(payload).digest('hex') })
    if (owner === 'raw') assert.deepEqual(Buffer.from(payload), bytes)
    else if (owner === 'lock') {
      assert.equal(offset, 20)
      assert.equal(payload[20], row.case.startsWith('manage') ? 3 : 0)
    } else {
      assert.equal(row.case, 'optional')
      assert.deepEqual(Buffer.from(payload), Buffer.from(owner === 'entry' ? 'other' : ''))
    }
  }
}

for (const series of ['data2', 'fixed']) {
  for (const side of ['before', 'after']) {
    const rows = JSON.parse(readFileSync(join(dir, series + '-' + side + '-transport.json')))
    const ledger = JSON.parse(readFileSync(join(dir, series + '-' + side + '.json')))
    const measured = new Map(ledger.paired.filter(row => row.entry === 'unlock').map(row => [row.case, row.native]))
    measured.set('missing_verifier', ledger.missing_verifier)
    assert.equal(measured.size, rows.length)
    assert.equal(rows.length, 31)
    assert.equal(new Set(rows.map(row => row.case)).size, 31)
    assert.equal(rows.find(row => row.case === 'missing_verifier').transport, null)
    const calls = rows.filter(row => row.transport !== null)
    assert.ok(rows.some(row => row.case === 'optional'))
    assert.ok(rows.some(row => row.case === 'manage_short'))
    assert.equal(calls.length, 9)
    assert.equal(calls.filter(row => row.transport.exit_byte === 0).length, 6)
    const summary = calls.map(row => [row.case, row.exit, row.transport.exit_byte, row.transport.review])
    if (summaries.has(series)) assert.deepEqual(summary, summaries.get(series))
    else summaries.set(series, summary)
    for (const mode of ['compiled', 'independent']) {
      const sdk = await import(pathToFileURL(join(dir, side, 'unlock', mode, 'src/index.ts')))
      for (const row of rows) reviewWitness(sdk, measured.get(row.case), row)
      const review = (bytes, args, event) => sdk.reviewStatusVerifier('eth-proof', bytes, args, event)
      const success = { kind: 'waited', child_exit: 0 }
      const changed = Buffer.from(program)
      changed[0] ^= 1
      assert.throws(() => review(changed, [], success))
      assert.throws(() => review(program, Array.from({ length: 4 }, () => Uint8Array.of(0)), success))
      for (const { transport, exit } of calls) {
        const { argc, argv, inherited_fds, exit_byte } = transport
        assert.deepEqual([argc, argv, inherited_fds], [0, 0, 0])
        assert.ok(Number.isInteger(exit_byte) && exit_byte >= 0 && exit_byte <= 255)
        const child_exit = exit_byte > 127 ? exit_byte - 256 : exit_byte
        const result = review(program, [], { kind: 'waited', child_exit })
        assert.deepEqual(result, transport.review)
        assert.deepEqual(result.argv, [])
        assert.equal(result.binding.evidence_tier, 'trusted-external')
        assert.equal(result.binding.child_rejection, null)
        assert.equal(result.outcome.kind, child_exit === 0 ? 'resumed' : 'child-rejection')
        assert.equal(exit, child_exit === 0 ? 0 : 1)
      }
    }
  }
}

