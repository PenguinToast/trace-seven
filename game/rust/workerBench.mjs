// Run each implementation in a fresh Bun process. Reuse the exact signed
// commands captured by bench/engineTiming.mjs, with no database or socket.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const [, , input, root = '.'] = process.argv
if (!input || !process.versions.bun) throw Error('Usage: bun rust/workerBench.mjs trace.json [game-directory]')
const source = name => import(pathToFileURL(resolve(root, name)).href)
const { Match } = await source('engine.ts')
const { playedMove, resolvedMove } = await source('engine/playbackMove.ts')
const { archiveStep, readStored } = await source('server/boardStorage.ts')
const games = JSON.parse(readFileSync(input, 'utf8')).filter(game => game.args.at(-1) === 'full')
const moves = games.reduce((sum, game) => sum + game.trace.length, 0)
assert(moves > 0)
const paired = process.env.TRACE7_WORKER === '1' && process.env.TRACE7_NATIVE_ARCHIVE && process.env.TRACE7_NATIVE_RECORD
const format = paired ? process.env.TRACE7_STORAGE_FORMAT ?? 'cbor' : 'json'
const version = format === 'cbor' ? 4 : format === 'postcard' ? 5 : 3

// Measure the calling thread, including synchronous Rust calls. Background
// threads and time spent descheduled do not contribute to these figures.
function cpu() {
  const { user, system } = process.threadCpuUsage()
  return user + system
}

function sample(digest) {
  let opening = 0, apply = 0, project = 0, save = 0, bytes = 0
  for (const { args, trace, winner } of games) {
    const start = cpu()
    const game = new Match(...args.map(v => v ?? undefined))
    let previous, frame = game.frame(), rev = 0
    function record(playback) {
      const row = archiveStep({ frame, menu: game.menu(), build: 'bench', recordedAt: 1800000000000 },
        playback, rev++, previous, game)
      previous = row.base
      bytes += row.bytes.length
      if (row.bytes[2] !== version) throw Error('Unexpected save version at revision ' + (rev - 1))
      if (digest) digest.update(JSON.stringify(frame)).update(readStored(row.bytes).hash)
    }
    record({ kind: 'opening' })
    opening += cpu() - start
    for (const key of trace) {
      const t0 = cpu()
      const move = playedMove(frame[game.actingSeat], key)
      const playback = resolvedMove(move, game.apply(game.actingSeat, key))
      const t1 = cpu()
      frame = game.frame()
      const t2 = cpu()
      record(playback)
      apply += t1 - t0
      project += t2 - t1
      save += cpu() - t2
    }
    assert.equal(game.winner, winner)
  }
  return { opening, apply, project, save, updates: apply + project + save, bytes }
}

const digest = createHash('sha256')
const { bytes } = sample(digest)
const samples = Array.from({ length: 4 }, () => sample())
for (const row of samples) assert.equal(row.bytes, bytes)
console.log(JSON.stringify({ games: games.length, moves, version, digest: digest.digest('hex'), samples }))
