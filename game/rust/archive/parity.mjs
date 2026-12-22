// Run in Bun with TRACE7_NATIVE_ARCHIVE set. Supply the same reviewed v3
// bytes to both readers, including branches recorded before timestamps.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { isMainThread } from 'node:worker_threads'
import { brotliDecompressSync, deflateSync } from 'node:zlib'
import { expandArchive, readStored } from '../../server/boardStorage.ts'
import { PositionLinks } from '../../engine/restore/positionLinks.ts'
import { matchHistory } from '../../server/history.ts'
import { recoverBranch } from '../../server/nativeArchive.ts'

if (isMainThread) {
  // Like the archive queue, measure inside a dedicated worker without the
  // cooperative pauses needed on the command thread.
  const worker = new Worker(new URL(import.meta.url))
  worker.onmessage = ({ data }) => { console.log(data); worker.terminate() }
  worker.onerror = event => { console.error(event); process.exit(1) }
} else {
  postMessage(await compare())
}

function reference(rows) {
  let base
  for (const { frame, rev } of rows) base = expandArchive(readStored(frame), rev, base)
  return { ...base } // Project every seat and verify the destination hash.
}

async function compare() {
  const files = new URL('../../tests/recovery/positions.br', import.meta.url)
  const samples = JSON.parse(brotliDecompressSync(readFileSync(files)).toString())
  const rounds = Number(process.env.TRACE7_ARCHIVE_ROUNDS ?? 0)
  assert(Number.isSafeInteger(rounds) && rounds >= 0)
  let branches = 0, replays = 0
  const timings = {}
  for (const { frames } of samples) {
    if (!frames?.length) continue
    const rows = frames.map((bytes, rev) => ({ rev, parent: rev - 1, frame: Buffer.from(bytes, 'base64') }))
    const native = recoverBranch(rows)
    assert.ok(native, 'Rust reader unavailable or unable to recover branch ' + branches)
    assert.deepEqual(native.base, reference(rows))
    const pieces = native.base.state.engine?.pieces
    if (pieces) {
      assert.ok(native.bindings, 'Missing native copy bindings')
      // Reading an older installation may rename flags. Both readers
      // must detach their mutable bags from the authenticated image.
      const expected = new PositionLinks(), actual = new PositionLinks()
      expected.loadCards(pieces)
      actual.loadCards(pieces, native.bindings)
      const keys = Object.keys(pieces)
      for (const [index, uid] of keys.entries()) {
        const left = expected.piece.read(uid), right = actual.piece.read(uid)
        const [host, installation, counters] = native.bindings[index]
        assert.equal(right.host, host < 0 ? undefined : actual.piece.read(keys[host]))
        assert.equal(host < 0 ? undefined : keys[host], pieces[uid].host)
        for (const [key, slot] of [['marks', installation], ['counters', counters]]) {
          const owner = typeof pieces[uid][key] === 'string' ? pieces[uid][key] : uid
          assert.equal(keys[slot], owner)
          assert.equal(right[key], actual.piece.read(owner)[key])
          assert.notEqual(right[key], pieces[owner][key])
          assert.deepEqual(right[key], left[key])
        }
        assert.equal(left.uid, right.uid)
        assert.equal(left.card, right.card)
        assert.equal(left.rezzed, right.rezzed)
        assert.equal(left.faceup, right.faceup)
      }
    }
    branches++
    if (rows.length === 1) continue
    const path = rows.map(({ rev, parent, frame }) => ({ rev, parent, side: readStored(frame).playback.actor ?? 'corp' }))
    const match = { id: 'compatibility', head: path.at(-1).rev, branch: 0, version: 'frozen', seats: { corp: {}, runner: {} } }
    let reads = 0
    const db = { async query(_, [, first, last]) {
      reads += last - first + 1
      return { rows: rows.slice(first, last + 1) }
    } }
    const archive = matchHistory(db)
    async function tape(viewer, rust, passes = 1) {
      const bookmark = { move: 5 }
      const seat = viewer === 'runner' ? 'runner' : 'corp'
      const before = reads
      const playback = await archive.playbackRecording(match, seat, viewer, path, 2, bookmark, true, rust)
      assert.equal(reads - before, passes * rows.length, 'each pass should fetch every frame exactly once')
      return { playback, bookmark }
    }
    for (const viewer of ['corp', 'runner', 'omni']) {
      const run = rust => tape(viewer, rust)
      assert.equal(JSON.stringify(await run(true)), JSON.stringify(await run(false)))
      replays++
      if (rounds && rows.length >= 128) timings[viewer] = await paired(rounds, run)
    }
    if (rounds && rows.length >= 128)
      timings.recovery = await paired(rounds, rust => rust ? recoverBranch(rows) : reference(rows))

    // A legacy JSON extension can contain an isolated UTF-16 surrogate.
    // Trigger the fallback on the final batch, after advancing the bookmark.
    const head = rows.at(-1).frame
    rows.at(-1).frame = Buffer.concat([head.subarray(0, 3),
      deflateSync(JSON.stringify({ ...readStored(head), extension: '\udfff' }))])
    assert.equal(recoverBranch(rows), undefined)
    assert.deepEqual(await tape('runner', true, 2), await tape('runner', false))
    rows.at(-1).frame = head

    // A valid head does not authorize a corrupted intermediate observation.
    const original = rows[2].frame
    const saved = readStored(original)
    rows[2].frame = Buffer.concat([original.subarray(0, 3),
      deflateSync(JSON.stringify({ ...saved, reversible: !saved.reversible }))])
    for (const native of [true, false]) await assert.rejects(tape('corp', native))
    rows[2].frame = original
    rows.at(-1).frame = rows.at(-1).frame.subarray(0, -1)
    assert.equal(recoverBranch(rows), undefined)
  }
  return { branches, replays, rounds, medianWorkerCpuMs: timings }
}

async function paired(rounds, run) {
  const samples = [[], []]
  for (let i = 0; i < rounds + 4; i++) {
    for (const rust of i % 2 ? [true, false] : [false, true]) {
      const start = process.threadCpuUsage()
      await run(rust)
      const { user, system } = process.threadCpuUsage(start)
      if (i >= 4) samples[Number(rust)].push((user + system) / 1000)
    }
  }
  const [bun, rust] = samples.map(values => values.sort((a, b) => a - b)[Math.floor(values.length / 2)])
  return { bun, rust }
}
