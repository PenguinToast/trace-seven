// Supply a trace captured once with bench/engineTiming.mjs capture.
// Measure just the encoder including FFI and data transfer. Compare every
// header, delta and checksum with Bun and open the mixed branch in Bun.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Match } from '../../engine.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { playedMove, resolvedMove } from '../../engine/playbackMove.ts'
import { archiveStep, encodePosition, expandArchive, offerFingerprint, readStored, storageVersion } from '../../server/boardStorage.ts'
import { nativeRecord } from '../../server/nativeRecord.ts'
import { positionEncoder } from '../../server/positionJSON.ts'

assert(nativeRecord, 'Set TRACE7_NATIVE_RECORD to the release library and run this check under Bun')
const paired = process.env.TRACE7_WORKER === '1' && process.env.TRACE7_NATIVE_ARCHIVE
const format = paired ? process.env.TRACE7_STORAGE_FORMAT ?? 'cbor' : 'json'
const version = format === 'cbor' ? 4 : format === 'postcard' ? 5 : 3
const encoder = positionEncoder('live')
const bun = ({ header, rev, state, previous }) => encodePosition(header, rev, state, previous, encoder)
const rust = ({ header, rev, state, previous }) => nativeRecord({ ...header, rev, state }, previous?.state)

// Numeric keys, non-ASCII values, lone surrogates, changed key order,
// repeated messages, partial window reuse, a nested edit and a splice.
let previous
const entry = { visibility: 7, value: '雪\ud800' }
const facts = [
  { z: 1, '10': 10, '2': 2, '01': 1, messages: [entry, entry, 1, 2, 3, 4] },
  { messages: [{ ...entry, visibility: 1 }, 1, 2, 3, 4, null], z: 12 },
  { messages: [null, 1, 2, 3, 4, null, 1e21], z: 1e-7 },
]
for (const [rev, value] of facts.entries()) {
  const header = { formatVersion: storageVersion, playback: rev ? { kind: 'private', actor: 'corp' } : { kind: 'opening' },
    reversible: false, base: previous?.rev }
  const row = { header, rev, state: { facts: value }, previous }
  const native = rust(row)
  // CBOR and Postcard strings require valid UTF-8. A replacement that
  // contains a lone surrogate must stay with the reference writer.
  if (version !== 3 && rev === 0) assert.equal(native, undefined)
  if (native === undefined) assert(version !== 3 && rev < 2)
  else assert.deepEqual(readStored(native), readStored(bun(row)))
  previous = row
}
assert.equal(nativeRecord({ state: { '𐀀': true } }), undefined)

const rows = []
let bunBytes = 0, rustBytes = 0
for (const { args, trace, winner } of JSON.parse(readFileSync(process.argv[2], 'utf8'))) {
  if (args.at(-1) !== 'full') continue
  const game = new Match(...args.map(arg => arg ?? undefined))
  let frame, previous, restored, rev = 0
  function record(playback) {
    frame = game.frame()
    const menu = game.menu(), build = 'bench'
    const { bytes, base } = archiveStep({ frame, menu, build, recordedAt: 1800000000000 }, playback, rev, previous, game)
    const header = { formatVersion: storageVersion, base: previous?.rev, build, playback,
      offer: game.winner ? undefined : offerFingerprint(frame[frame.corp.decision], menu), reversible: frame.reversible }
    const row = { header, rev, state: base.state, previous }
    const reference = bun(row), native = rust(row)
    assert(native, 'Unexpected native fallback at ' + rev)
    assert.equal(native[2], version)
    assert.equal(bytes[2], native[2])
    const expected = readStored(reference)
    assert.deepEqual(readStored(bytes), expected)
    assert.deepEqual(readStored(native), expected)
    restored = expandArchive(readStored(rev % 2 ? bytes : reference), rev, restored)
    assert(sameJSON(restored.boards, base.boards))
    rows.push(row)
    previous = base
    bunBytes += reference.length
    rustBytes += bytes.length
    rev++
  }
  record({ kind: 'opening' })
  for (const key of trace) {
    const move = playedMove(frame[game.actingSeat], key)
    record(resolvedMove(move, game.apply(game.actingSeat, key)))
  }
  assert.equal(game.winner, winner)
}
assert(rows.length)
function cpu() {
  const { user, system } = process.threadCpuUsage()
  return (user + system) / 1000
}
function measure(encode) {
  const before = cpu()
  for (const row of rows) encode(row)
  return cpu() - before
}
const pairs = []
for (let i = -2; i < 7; i++) {
  const pair = i % 2 ? { rust: measure(rust), bun: measure(bun) } : { bun: measure(bun), rust: measure(rust) }
  if (i >= 0) pairs.push(pair)
}
const median = name => pairs.map(p => p[name]).sort((a, b) => a - b)[3]
console.log(JSON.stringify({ positions: rows.length, bunBytes, rustBytes, cpuMs: { bun: median('bun'), rust: median('rust') }, pairs }))
