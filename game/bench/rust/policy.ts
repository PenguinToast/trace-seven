/** A single-process TS reference for the manual policy transport. */
import { readFileSync, readSync, writeSync } from 'node:fs'
import type { Deck } from '../../catalog.ts'
import type { Side, View } from '../../types.ts'
import { Match } from '../../engine.ts'
import { POLICY_MAGIC, POLICY_LIMIT, RunHistory, observation, forcedPasses, words } from './tensor.ts'

interface Slot {
  id: number
  step: number
  passes: number
  view?: View
  game: Match
  previous: Partial<Record<Side, number[]>>
  history?: RunHistory
}
const spec: { seed: string; games: number; parallel: number; pairs: [Deck, Deck][]; forced_passes?: boolean;
  live_ice?: boolean; subroutines?: boolean; captions?: boolean; run_history?: boolean; corp_text?: boolean;
  access_links?: boolean; ordinals?: number[] } =
  JSON.parse(readFileSync(process.argv[2], 'utf8'))
if ((spec.access_links !== undefined && typeof spec.access_links !== 'boolean') ||
    (spec.access_links && (!spec.run_history || spec.corp_text)) ||
    (spec.corp_text !== undefined && typeof spec.corp_text !== 'boolean') || (spec.corp_text && !spec.run_history) ||
    (spec.run_history !== undefined && typeof spec.run_history !== 'boolean') || (spec.run_history && !spec.captions) ||
    (spec.captions !== undefined && typeof spec.captions !== 'boolean') || (spec.captions && !spec.subroutines) ||
    (spec.subroutines !== undefined && typeof spec.subroutines !== 'boolean') ||
    (spec.live_ice !== undefined && typeof spec.live_ice !== 'boolean') || (spec.subroutines && !spec.live_ice))
  throw Error('Invalid observation profile')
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
      // A recovery batch retains the original global chance stream while
      // routing rows locally. A retired trajectory never resumes in this driver.
      const ordinal = spec.ordinals ? spec.ordinals[id] : id
      if (!Number.isSafeInteger(ordinal) || ordinal < 0) throw Error('Invalid deal ordinal')
      const game = new Match(spec.seed + '/' + ordinal, c, r, undefined, undefined, false,
        c.format === r.format ? c.format : undefined, timing, 'headless')
      lanes[i] = { id, game, step: 0, passes: 0, previous: {}, history: spec.run_history ? new RunHistory() : undefined }
    }
    const slot = lanes[i]
    if (!slot) continue
    if (slot.step >= POLICY_LIMIT) throw Error('Incomplete manual game')
    const { game, previous, id } = slot
    const [corp, runner] = spec.pairs[id % spec.pairs.length]
    const side = game.actingSeat, v = slot.view ?? game.project(side)
    const row = observation(v, side === 'corp' ? runner.cards : corp.cards, previous[side],
      spec.live_ice, spec.subroutines, spec.captions, slot.history, spec.corp_text, spec.access_links)
    const packed = words(row)
    rows.push(Buffer.from(Uint32Array.of(id, packed.length).buffer), Buffer.from(packed.buffer))
    dispatch.push(choice => {
      if (!v.actions[choice]) throw Error('Invalid policy index')
      previous[side] = row.actions[choice]
      game.apply(side, v.actions[choice].key)
      slot.step++
      if (spec.forced_passes) {
        const { passes, view } = forcedPasses(game, slot.step)
        slot.passes += passes
        slot.step += passes
        slot.view = view
      }
      if (game.winner) {
        done.push(id, Number(game.winner === 'runner'), slot.step)
        if (spec.forced_passes) done.push(slot.passes)
        lanes[i] = undefined
      }
    })
  }
  const n = dispatch.length
  const magic = POLICY_MAGIC + 4 * (Number(!!spec.live_ice) + Number(!!spec.subroutines) + Number(!!spec.captions) +
    Number(!!spec.run_history) + Number(!!spec.corp_text) + 2 * Number(!!spec.access_links)) + Number(!!spec.forced_passes)
  const terminal = spec.forced_passes ? 4 : 3
  const packet = Buffer.concat([Buffer.from(Uint32Array.of(magic, 0, n, done.length / terminal, ...done).buffer), ...rows])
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
