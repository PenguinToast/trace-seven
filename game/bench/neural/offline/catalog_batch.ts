/** Batched CPU self-play on the full legal coverage schedule.
 * Only acting-seat observations leave the engine before the game ends. */
import { once } from 'node:events'
import { endianness } from 'node:os'
import { createInterface } from 'node:readline'
import type { Deck } from '../../../catalog.ts'
import type { Side } from '../../../types.ts'
import { coverage } from './catalog_coverage.ts'
import { openEngine, replay } from './catalog_oracle.ts'
import { checkVisible } from './catalog_preflight.ts'
import { encoder, profile, checkFrame, visibleInstalls } from './expanded_catalog.ts'

export async function play(engine: Awaited<ReturnType<typeof openEngine>>,
  pairs: { corp: Deck; runner: Deck; seed: string }[]) {
  const { Match, ext } = engine
  const { RunHistory, policyObservation, words, POLICY_LIMIT } = await encoder(ext)
  let hostedMenus = 0
  function* run({ corp, runner, seed }: typeof pairs[number]) {
    const options = { corp: { manualWindows: true }, runner: { manualWindows: true } }
    const g = new Match(seed, corp, runner, undefined, undefined, false, corp.format, options, 'headless')
    const history = new RunHistory(), previous: Partial<Record<Side, number[]>> = {}
    let steps = 0, passes = 0
    while (!g.winner) {
      if (++steps > POLICY_LIMIT) throw Error('Unfinished game ' + seed)
      const side = g.actingSeat, projected = g.project(side), v = visibleInstalls(projected)
      if (v !== projected) hostedMenus++
      if (v.side !== side || !v.actions.length) throw Error('Invalid decision ' + seed)
      if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
        passes++
        g.apply(side, v.actions[0].key)
        continue
      }
      checkVisible(v, ext.map)
      const opponent = side === 'corp' ? runner : corp
      const row = policyObservation(v, opponent.cards, previous[side], profile, history)
      const packed = words(row)
      checkFrame(packed, side, v.actions.length)
      const buf = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      const choice: number = yield { side, row: (endianness() === 'BE' ? buf.swap16() : buf).toString('base64') }
      if (!Number.isSafeInteger(choice) || choice < 0 || choice >= v.actions.length) throw Error('Illegal move')
      previous[side] = (row.historyActions ?? row.actions)[choice]
      g.apply(side, v.actions[choice].key)
    }
    return { steps, passes, winner: g.winner }
  }

  const input = createInterface({ input: process.stdin })
  const replies = input[Symbol.asyncIterator]()
  try {
    const games = pairs.map(run)
    const events = games.map(game => game.next())
    let active = games.map((_, i) => i)
    while (active.length) {
      const batch = [], results = [], waiting = []
      for (const i of active) {
        const e = events[i]
        if (e.done) results.push({ deal: i, ...e.value })
        else {
          batch.push({ i, ...e.value })
          waiting.push(i)
        }
      }
      if (!process.stdout.write(JSON.stringify({ batch, results }) + '\n')) await once(process.stdout, 'drain')
      active = waiting
      if (!active.length) break
      const line = await replies.next()
      if (line.done) throw Error('Missing policy reply')
      const moves = JSON.parse(line.value)
      if (!Array.isArray(moves) || moves.length !== active.length) throw Error('Wrong response count')
      active.forEach((i, j) => { events[i] = games[i].next(moves[j]) })
    }
  } finally {
    console.error('Hosted install menus', hostedMenus)
    input.close()
    process.stdin.pause()
  }
}

if (import.meta.main) {
  const [game, mode, path, ...extra] = process.argv.slice(2)
  const { pairs, summary } = await coverage(game)
  if (extra.length || summary.hash !== '786529f64c8129d9dd8ae6819acfbecb50cc9d99b8058c14bfd1aa36dcb616a8')
    throw Error('Wrong coverage schedule')
  const engine = await openEngine(game)
  if (mode === '--play' && !path) await play(engine, pairs)
  else if (mode === '--audit' && path) {
    const tapes = await replay(engine, pairs.map(p => [p.corp, p.runner]), { auditPath: path })
    console.log(JSON.stringify(tapes))
  } else throw Error('Expected MAIN_GAME --play or MAIN_GAME --audit PATH')
}
