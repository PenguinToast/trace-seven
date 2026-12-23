import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'

const gate = fileURLToPath(new URL('./checkReplayAudit.mjs', import.meta.url))
const base = { family: 'room', length: 3, siblings: 1 }
const mismatch = { ...base, index: 1, mode: 'recorded', rev: 4, kind: 'order', error: 'ambiguous' }
const match = { ...base, index: 2, mode: 'seeded', shuffles: 0 }
const jsonl = rows => rows.map(row => JSON.stringify(row) + '\n').join('')

function run(manifest, results) {
  const cwd = mkdtempSync(join(tmpdir(), 'replay-gate-'))
  try {
    writeFileSync(join(cwd, 'manifest'), manifest)
    writeFileSync(join(cwd, 'results'), results)
    return spawnSync(process.execPath, [gate, 'manifest', 'results'], { cwd, encoding: 'utf8' })
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
}

test('only unresolved replays reach verifyFacts in manifest order and filename format', () => {
  const result = run('00000\n100002\n00001\n00002\n00003\n00004\n', jsonl([
    mismatch, { ...match, compatiblePaths: 2, reconstruction: 'plausible' }, { index: 0, mode: 'expired' },
    { ...base, index: 3, mode: 'checkpoint' }, { ...base, index: 100002, mode: 'seeded', error: 'outcome' },
    { ...match, index: 4, mode: 'recorded', shuffles: 1, reconstruction: 'witness-only' },
  ]))
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, '100002\n00001\n')
  assert.deepEqual(JSON.parse(result.stderr), {
    total: 6, expired: 1, checkpoint: 1, seeded: 2, recorded: 2,
    playbackReconstructed: 2, multiplePaths: 1, witnessOnly: 1, frames: 20, needsHistoricalVerification: 2,
  })
})

function rejected(manifest, results) {
  const result = run(manifest, results)
  assert.equal(result.status, 1)
  assert.equal(result.stdout, '')
  assert.doesNotMatch(result.stderr, /private-marker/)
}

test('gaps, duplicates, substitutions and truncation fail before emitting the first mismatch', () => {
  const manifest = '00001\n00002\n'
  rejected('00001\n1\n', jsonl([mismatch]))
  rejected(manifest, jsonl([mismatch]))
  rejected(manifest, jsonl([mismatch, mismatch]))
  rejected(manifest, jsonl([mismatch, { ...match, index: 3 }]))
  rejected(manifest, jsonl([mismatch, match]).trimEnd())
  rejected(manifest, jsonl([mismatch]) + '{"private-marker":\n')
})

test('checkpoints, expired rows and fatal audit failures cannot bypass live verification', () => {
  for (const row of [
    { mode: 'checkpoint', error: 'credits' },
    { mode: 'expired', error: 'panic' },
    { mode: 'unknown', shuffles: 0 },
    { mode: 'seeded' },
    { mode: 'recorded', shuffles: 0, compatiblePaths: 0 },
    { mode: 'recorded', shuffles: 0, compatiblePaths: 2, reconstruction: 'one-survivor' },
    { mode: 'recorded', shuffles: 1, compatiblePaths: 1, reconstruction: 'witness-only' },
    ...['panic', 'history budget', 'private-marker'].map(error => ({ mode: 'recorded', rev: 1, kind: 'draw', error })),
  ]) rejected('00001\n00002\n', jsonl([mismatch, { ...base, index: 2, ...row }]))
})
