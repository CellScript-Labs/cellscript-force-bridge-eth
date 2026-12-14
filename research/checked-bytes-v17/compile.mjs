// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [compiler, before, after, output] = process.argv.slice(2)
const read = path => JSON.parse(readFileSync(path))
const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const entries = [
  { file: './programs/lock', name: 'unlock', kind: 'lock' },
  ...['bridge', 'light', 'simple', 'recipient', 'native_recipient']
    .map(name => ({ file: './programs/types', name, kind: 'action' }))
]
const records = []
for (const { file, name, kind } of entries) {
  const sides = []
  for (const [side, source] of [['before', before], ['after', after]]) {
    const folder = join(output, side, name)
    mkdirSync(folder, { recursive: true })
    const run = (...args) => execFileSync(compiler, args, { cwd: source, stdio: ['ignore', 'pipe', 'inherit'] })
    const modes = []
    for (const mode of ['compiled', 'independent']) {
      const elf = join(folder, mode + '.elf')
      const sdk = join(folder, mode)
      run(file, '--entry-' + kind, name, '--target', 'riscv64-elf', '--target-profile', 'ckb',
        '--artifact-assurance', mode, '-o', elf)
      run('verify-artifact', elf, '--expect-target-profile', 'ckb', '--deny-fail-closed',
        '--verify-sources', '--artifact-assurance', mode)
      const meta = read(elf + '.meta.json')
      const plans = meta.runtime.proof_plan
      assert.ok(plans.length > 0)
      assert.equal(meta.runtime.proof_plan_soundness.issue_count, 0)
      assert.equal(meta.runtime.proof_plan_soundness.checked_records, plans.length)
      assert.deepEqual(meta.runtime.fail_closed_runtime_features ?? [], [])
      const endpoints = meta[kind + 's'].filter(row => row.name === name)
      assert.equal(endpoints.length, 1)
      const [entry] = endpoints
      run('gen-builder', '--target', 'typescript', '--metadata', elf + '.meta.json', '-o', sdk)
      const manifest = read(join(sdk, 'cellscript-builder-manifest.json'))
      assert.equal(manifest.artifact_hash, meta.artifact_hash)
      assert.equal(manifest.verified_bundle_id, meta.verified_artifact.verified_bundle_id ?? null)
      const generated = manifest[kind + 's'].filter(row => row.name === name)
      assert.equal(generated.length, 1)
      if (kind === 'lock') assert.deepEqual(generated[0].effects, entry.effects)
      else assert.deepEqual(generated[0].runtime_accesses, entry.ckb_runtime_accesses)
      const log = execFileSync('npm', ['test'], { cwd: sdk, encoding: 'utf8' })
      const count = key => Number(log.match(new RegExp('^# ' + key + ' ([0-9]+)$', 'm'))?.[1])
      assert.ok(count('pass') > 0 && count('fail') === 0 && count('skipped') >= 0)
      const code = readFileSync(elf)
      const record = {
        elf: sha(code), bytes: code.length, proofs: plans.length, effects: entry.effects,
        verifiers: meta.runtime.trusted_external_verifiers ?? [], accesses: entry.ckb_runtime_accesses, failure: meta.typed_semantics.failure_abi,
        passed: count('pass'), skipped: count('skipped')
      }
      assert.equal(record.verifiers.length, kind === 'lock' ? 1 : 0)
      assert.equal(manifest.status_verifiers.length, record.verifiers.length)
      if (kind === 'lock') {
        assert.equal(record.verifiers[0].adapter, 'no-args-v1')
        assert.equal(record.verifiers[0].compiler_proves_internal_semantics, false)
        const { name, scope, operation, adapter, code_hash, evidence_tier } = record.verifiers[0]
        assert.deepEqual(manifest.status_verifiers, [{ name, scope, operation, adapter, code_hash, evidence_tier, child_rejection: null }])
      }
      modes.push({ record, plans })
      records.push({ name, side, mode, ...record })
    }
    assert.deepEqual(modes[0], modes[1])
    assert.deepEqual(readFileSync(join(folder, 'compiled.elf')), readFileSync(join(folder, 'independent.elf')))
    copyFileSync(join(folder, 'compiled.elf'), join(output, side, name + '.elf'))
    sides.push(modes[0].record)
  }
  assert.deepEqual(sides[0].verifiers, sides[1].verifiers)
  assert.deepEqual(sides[0].failure, sides[1].failure)
  assert.deepEqual(sides[0].effects, sides[1].effects)
}
writeFileSync(join(output, 'admission.json'), JSON.stringify(records, null, 2) + '\n')
