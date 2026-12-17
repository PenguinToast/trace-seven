/** A single-process TS reference for the manual policy transport. */
import { readFileSync, readSync, writeSync } from 'node:fs'
import type { Deck } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import { Match } from '../../engine.ts'
import { compact, words } from './tensor.ts'

interface Slot {
  id: number
  step: number
  game: Match
  previous: Partial<Record<Side, number[]>>
}
const spec: { seed: string; games: number; parallel: number; pairs: [Deck, Deck][] } =
  JSON.parse(readFileSync(process.argv[2], 'utf8'))
const lanes = Array<Slot | undefined>(Math.min(spec.games, spec.parallel)).fill(undefined)
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const done: number[] = []
let next = 0
while (true) {
  const rows: Buffer[] = []
  const dispatch: ((choice: number) => void)[] = []
  for (let i = 0; i < lanes.length; i++) {
    if (!lanes[i] && next < spec.games) {
      const id = next++
      const [c, r] = spec.pairs[id % spec.pairs.length]
      const game = new Match(spec.seed + '/' + id, c, r, undefined, undefined, false,
        c.format === r.format ? c.format : undefined, timing, 'headless')
      lanes[i] = { id, game, step: 0, previous: {} }
    }
    const slot = lanes[i]
    if (!slot) continue
    if (slot.step >= 6000) throw Error('Incomplete manual game')
    const { game, previous, id } = slot
    const [corp, runner] = spec.pairs[id % spec.pairs.length]
    const side = game.actingSeat, v = game.project(side)
    const row = compact(v, side === 'corp' ? runner.cards : corp.cards, previous[side])
    const packed = words(row)
    rows.push(Buffer.from(Uint32Array.of(id, packed.length).buffer), Buffer.from(packed.buffer))
    dispatch.push(choice => {
      if (!v.actions[choice]) throw Error('Invalid policy index')
      previous[side] = row.actions[choice]
      game.apply(side, v.actions[choice].key)
      slot.step++
      if (game.winner) {
        done.push(id, Number(game.winner === 'runner'), slot.step)
        lanes[i] = undefined
      }
    })
  }
  const n = dispatch.length
  const packet = Buffer.concat([Buffer.from(Uint32Array.of(0x37545001, 0, n, done.length / 3, ...done).buffer), ...rows])
  packet.writeUInt32LE(packet.length - 16, 4)
  done.length = 0
  let offset = 0
  while (offset < packet.length) offset += writeSync(1, packet, offset, packet.length - offset)
  if (!n) break
  const answers = Buffer.allocUnsafe(n * 4)
  offset = 0
  while (offset < answers.length) {
    const got = readSync(0, answers, offset, answers.length - offset, null)
    if (!got) throw Error('Incomplete policy answers')
    offset += got
  }
  dispatch.forEach((apply, i) => apply(answers.readUInt32LE(i * 4)))
}
