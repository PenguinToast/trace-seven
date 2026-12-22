// From game/, run node --experimental-strip-types rust/codec/check.mjs [--debug].
// Generate the same legal opening in separate writers and read a branch
// spanning all three formats. This check needs neither PostgreSQL nor Bun.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads'

const file = fileURLToPath(import.meta.url)
const library = { darwin: 'libtrace7_codec.dylib', win32: 'trace7_codec.dll' }[process.platform] ?? 'libtrace7_codec.so'
const target = process.env.CARGO_TARGET_DIR || fileURLToPath(new URL('../target/', import.meta.url))
process.env.TRACE7_NODE_CODEC = resolve(target, process.argv.includes('--debug') ? 'debug' : 'release', library)
const { archiveStep, readStored, expandArchive, verifyPosition, playbackCompactor } = await import('../../server/boardStorage.ts')

if (process.argv.includes('--write')) {
  const { Match } = await import('../../engine.ts')
  const { decks } = await import('../../catalog.ts')
  const game = new Match('mixed-storage', decks['starter-corp'], decks['starter-runner'])
  let previous
  const frames = ['opening', 'corp', 'runner'].map((actor, rev) => {
    if (rev) game.apply(actor, game.project(actor).actions.find(a => a.kind === 'keep').key)
    const movement = rev ? { actor, kind: 'keep' } : { kind: 'opening' }
    const { bytes, base } = archiveStep({ frame: game.frame(false), menu: game.menu(), build: 'test' },
      movement, rev, previous, game)
    previous = base
    return bytes.toString('base64')
  })
  process.stdout.write(JSON.stringify(frames))
} else if (isMainThread) {
  const variants = ['json', 'cbor', 'postcard'].map((format, i) => {
    const args = ['--experimental-strip-types', file, ...process.argv.slice(2), '--write']
    const child = spawnSync(process.execPath, args, { env: { ...process.env, TRACE7_STORAGE_FORMAT: format } })
    assert.equal(child.status, 0, child.stderr.toString())
    return JSON.parse(child.stdout).map(raw => {
      const row = Buffer.from(raw, 'base64')
      assert.equal(row[2], 3 + i)
      if (i) {
        assert.throws(() => readStored(row.subarray(0, -1)), /incomplete/)
        assert.throws(() => readStored(Buffer.concat([row, Buffer.of(0)])), /incomplete/)
      }
      return row
    })
  })
  const rows = variants.map((frames, rev) => {
    assert.deepEqual(frames.map(readStored), variants[0].map(readStored))
    return frames[rev]
  })
  // The archive and compaction threads load independent addon instances.
  await Promise.all([rows, [variants[2][0], variants[0][1], variants[1][2]]].map(workerData =>
    new Promise((resolve, reject) => {
      const worker = new Worker(new URL(import.meta.url), { workerData, argv: process.argv.slice(2) })
      let checked = false
      worker.once('message', count => { checked = count === rows.length })
      worker.on('error', reject)
      worker.once('exit', code => checked && !code ? resolve() : reject(Error('Worker failed')))
    })))
  console.log('Mixed JSON, CBOR and Postcard recovery, checksums and compaction passed.')
} else {
  const compact = playbackCompactor()
  let previous, stripped
  for (const [rev, row] of workerData.entries()) {
    const saved = readStored(row)
    const current = expandArchive(saved, rev, previous)
    verifyPosition(current, saved)
    assert.throws(() => verifyPosition(current, { ...saved, build: 'tampered' }), /incomplete/)
    const retained = readStored(compact(saved, rev, previous).bytes)
    stripped = expandArchive(retained, rev, stripped)
    verifyPosition(stripped, retained)
    assert.equal(stripped.state.engine, undefined)
    assert.deepEqual(stripped.boards, current.boards)
    previous = current
  }
  parentPort.postMessage(workerData.length)
}
