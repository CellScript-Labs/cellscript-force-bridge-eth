// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const [dir, child] = process.argv.slice(2)
const program = readFileSync(child)
const summaries = new Map()
for (const series of ['data2', 'fixed']) {
  for (const side of ['before', 'after']) {
    const rows = JSON.parse(readFileSync(join(dir, series + '-' + side + '-transport.json')))
    assert.equal(rows.length, 31)
    assert.equal(new Set(rows.map(row => row.case)).size, 31)
    assert.equal(rows.find(row => row.case === 'missing_verifier').transport, null)
    const calls = rows.filter(row => row.transport !== null)
    assert.equal(calls.length, 9)
    assert.equal(calls.filter(row => row.transport.exit_byte === 0).length, 6)
    const summary = calls.map(row => [row.case, row.exit, row.transport.exit_byte, row.transport.review])
    if (summaries.has(series)) assert.deepEqual(summary, summaries.get(series))
    else summaries.set(series, summary)
    for (const mode of ['compiled', 'independent']) {
      const sdk = await import(pathToFileURL(join(dir, side, 'unlock', mode, 'src/index.ts')))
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

