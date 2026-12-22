// From game/, capture once and replay the same trace with each version.
// ./with-bun bun bench/engineTiming.mjs capture [expanded.json] > /tmp/moves.json
// ./with-bun bun bench/engineTiming.mjs hash /tmp/moves.json
// ./with-bun bun bench/engineTiming.mjs timing /tmp/moves.json
// ./with-bun bun bench/engineTiming.mjs record /tmp/moves.json
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { Match } from '../engine.ts'

const [mode, path] = process.argv.slice(2)
const lanes = ['full', 'headless']
const read = path => JSON.parse(readFileSync(path, 'utf8'))

if (mode === 'capture') {
  const { engineGames } = await import('./engineGames.mjs')
  const games = [...engineGames(lanes, path && read(path).unlimited)]
  console.log(JSON.stringify(games))
} else if (mode === 'record') {
  const { archiveStep } = await import('../server/boardStorage.ts')
  const { playedMove, resolvedMove } = await import('../engine/playbackMove.ts')
  const hash = createHash('sha256'), times = []
  for (const { args, trace, winner } of read(path)) {
    if (args.at(-1) !== 'full') continue
    const g = new Match(...args.map(v => v ?? undefined))
    let previous, frame, revision = 0
    function record(playback) {
      frame = g.frame()
      const start = performance.now()
      // Fix the header across builds to compare the compressed bytes.
      const { bytes, base } = archiveStep({ frame, menu: g.menu(), build: 'bench' }, playback, revision++, previous, g)
      times.push(performance.now() - start)
      hash.update(bytes)
      previous = base
    }
    record({ kind: 'opening' })
    for (const key of trace) {
      const played = playedMove(frame[g.actingSeat], key)
      record(resolvedMove(played, g.apply(g.actingSeat, key)))
    }
    if (g.winner !== winner) throw Error('Outcome changed for ' + args[0])
  }
  if (!times.length) throw Error('No full positions')
  times.sort((a, b) => a - b)
  const percentile = p => times[Math.ceil(p * times.length) - 1]
  console.log(JSON.stringify({ positions: times.length, hash: hash.digest('hex'),
    mean: times.reduce((sum, ms) => sum + ms, 0) / times.length, median: percentile(.5), p95: percentile(.95) }))
} else if (mode === 'hash' || mode === 'timing') {
  const games = read(path)
  // Hash separately to keep serialization out of timing runs. Round 0 warms the runtime.
  for (let n = 0; n < (mode === 'hash' ? 1 : 4); n++) for (const lane of lanes) {
    const hash = mode === 'hash' ? createHash('sha256') : undefined
    let setup = 0, apply = 0, project = 0, moves = 0
    for (const { args, trace, winner } of games) {
      if (args.at(-1) !== lane) continue
      const start = performance.now()
      const g = new Match(...args.map(v => v ?? undefined))
      const view = () => lane === 'full' ? g.frame() : g.project(g.actingSeat)
      const initial = view()
      setup += performance.now() - start
      hash?.update(JSON.stringify(initial))
      for (const key of trace) {
        const t0 = performance.now()
        const result = g.apply(g.actingSeat, key)
        const t1 = performance.now()
        const board = view()
        const t2 = performance.now()
        apply += t1 - t0
        project += t2 - t1
        moves++
        hash?.update(JSON.stringify([result, board]))
      }
      if (g.winner !== winner) throw Error('Outcome changed for ' + lane + ' ' + args[0])
    }
    if (!moves) throw Error('No decisions for ' + lane)
    console.log(JSON.stringify(hash ? { lane, moves, hash: hash.digest('hex') } :
      { n, lane, moves, setup, apply, project, total: apply + project }))
  }
} else throw Error('Expected capture, hash, timing or record')
