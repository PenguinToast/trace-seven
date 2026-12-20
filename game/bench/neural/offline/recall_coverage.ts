/** From game/ run bun bench/neural/offline/recall_coverage.ts .neural/continued-e686
 * Append --frames for one JSON line per Runner observation before the summary.
 * Consumers must check the final summary and exit status before using any rows.
 * Sample deals 0, 19, ... 418 in each final E686 update. Count voluntary
 * Runner main-action menus, not games won or actual hidden assignments. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { join } from 'node:path'
import type { Memory } from '../../../ai/memory.ts'
import { knownCards, observeCards, rememberCards } from '../../../ai/revealed.ts'
import { cards } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import type { Side, View } from '../../../types.ts'
import type { Workload } from '../../rust/audit.ts'
import { auditPacker, forcedPasses, RunHistory } from '../../rust/tensor.ts'
import { seatEvidence } from '../worlds.ts'

// SHA-256 of workload, accepted choices and receipt file in that order.
const pins = {
  a: 'bdcedebfd799d2d9f097c4586ad5c52b71c02abe665a82fd8f9fa7c1272c29aa',
  b: '2214134bcdc69d5154547ee6e51ee576470517e01280743dd266b7d64ed502c8',
}
const prints = Object.keys(cards).sort()
export function totals() {
  return { games: 0, steps: 0, passes: 0, runnerRows: 0, voluntary: 0, menus: 0,
    rd: 0, hq: 0, both: 0, either: 0, rdBeyondPrior: 0, hqBeyondPrior: 0, eitherBeyondPrior: 0,
    rdAtLeast16: 0, hqAtLeast16: 0, unknownIce: 0, olderIce: 0, mixedIceAges: 0 }
}
type Counts = ReturnType<typeof totals>

/** Only the Runner's seat evidence enters this counter. A known HQ title
 * guarantees at least one copy, never an address. Age means continuous
 * observation of the same fact, not when a card really entered the zone. */
export class Recall {
  private memory: Memory = {}
  private row = 0
  private since = new Map<string, number>()
  private ice = new Map<string, number>()

  observe(v: View, previousPrint: string | undefined, counts: Counts) {
    assert(v.side === 'runner' && v.decision === 'runner' && v.eventCount !== undefined && v.events)
    observeCards(v, this.memory)
    const known = knownCards(v, this.memory)
    const top = known?.top[0]
    const held = (known?.hand ?? []).filter(id => !v.corp.hand.some(f => f.id === id))
    // A change of zone starts a fresh clock, even for the same print.
    const current = new Map<string, number>()
    const age = (key: string) => {
      const start = this.since.get(key) ?? this.row
      current.set(key, start)
      return this.row - start
    }
    const rdAge = top ? age('rd/' + top) : -1
    const hqAges = held.map(id => age('hq/' + id))
    this.since = current
    this.row++
    counts.runnerRows++

    // Handles only join visible ice backs on the same server. Reordering
    // there preserves age, moving away or disappearing resets it.
    const ice = new Map<string, number>(), ages = new Set<number>()
    for (const s of v.servers) for (const f of s.ice) {
      const key = s.id + '/' + f.uid
      const turn = this.ice.get(key) ?? v.turn
      ice.set(key, turn)
      if (!f.id && !f.seenId) ages.add(v.turn - turn)
    }
    this.ice = ice
    const voluntary = v.actions.length > 1
    counts.voluntary += Number(voluntary)
    const menu = voluntary && v.phase === 'action' && v.active === 'runner' && !v.run
    const evidence = { menu, rd: !!top, hq: held.length > 0 }
    if (!menu) return evidence
    counts.menus++
    counts.rd += Number(evidence.rd)
    counts.hq += Number(evidence.hq)
    counts.both += Number(evidence.rd && evidence.hq)
    counts.either += Number(evidence.rd || evidence.hq)
    // Zone 22 stores only the previous print, not its current location.
    const rd = !!top && top !== previousPrint
    const hq = held.some(id => id !== previousPrint)
    counts.rdBeyondPrior += Number(rd)
    counts.hqBeyondPrior += Number(hq)
    counts.eitherBeyondPrior += Number(rd || hq)
    counts.rdAtLeast16 += Number(rdAge >= 16)
    counts.hqAtLeast16 += Number(hqAges.some(n => n >= 16))
    counts.unknownIce += Number(ages.size > 0)
    counts.olderIce += Number([...ages].some(n => n > 0))
    counts.mixedIceAges += Number(ages.size > 1)
    return evidence
  }

  remember(v: View, choice: number) {
    rememberCards(v, v.actions[choice], this.memory)
  }
}

async function measure(root: string, arm: keyof typeof pins, frames: boolean) {
  const hash = createHash('sha256')
  function read(suffix: string) {
    const data = readFileSync(join(root, 'graph', arm + '-graph', '0023' + suffix + '.json'))
    hash.update(data)
    return JSON.parse(data.toString('utf8'))
  }
  const spec: Workload = read(''), tapes: number[][] = read('.choices'), { checked } = read('.audit')
  assert.equal(hash.digest('hex'), pins[arm], 'Different E686 inputs')
  assert(spec.current_links && spec.forced_passes && !spec.structured_runs && !spec.linked_choices &&
    spec.games === 432 && tapes.length === spec.games && checked.length === spec.games)
  const counts = totals()
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  for (let deal = 0; deal < 430; deal += 19) {
    const [corp, runner] = spec.pairs[deal]
    assert(corp.format === runner.format && (corp.format === 'standard' || corp.format === 'open'))
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format, timing, 'headless')
    const recall = new Recall(), history = new RunHistory()
    const pack = { corp: auditPacker(runner.cards, spec, history), runner: auditPacker(corp.cards, spec, history) }
    const previous: Partial<Record<Side, number[]>> = {}
    const digest = createHash('sha256'), word = Buffer.allocUnsafe(4)
    let steps = 0, passes = 0
    for (const choice of tapes[deal]) {
      const side = game.actingSeat
      const v = seatEvidence(game, game.project(side))
      assert(!game.winner && Number.isInteger(choice) && v.actions[choice])
      const prior = previous[side]
      const evidence = side === 'runner' ? recall.observe(v, prior && prints[prior[0] - 1], counts) : undefined
      // Hash the exact compact-9 bytes on this same replay, including both
      // registrations, the ordered legal actions and both seats' choices.
      const { packed, selected } = pack[side](v, prior, choice)
      const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      if (endianness() === 'BE') bytes.swap16()
      word.writeUInt32LE(bytes.length)
      digest.update(word).update(bytes)
      if (frames && evidence) {
        const row = JSON.stringify({ arm, deal, frame: bytes.toString('base64'), ...evidence })
        if (!process.stdout.write(row + '\n')) await once(process.stdout, 'drain')
      }
      word.writeUInt32LE(choice)
      digest.update(word)
      previous[side] = selected
      if (side === 'runner') recall.remember(v, choice)
      game.apply(side, v.actions[choice].key)
      const skip = forcedPasses(game, ++steps, true, history)
      steps += skip.passes
      passes += skip.passes
    }
    assert(game.winner)
    assert.deepEqual({ deal, steps, passes, winner: game.winner, digest: digest.digest('hex') }, checked[deal])
    counts.games++
    counts.steps += steps
    counts.passes += passes
  }
  assert.equal(counts.games, 23)
  assert.equal(counts.either, counts.rd + counts.hq - counts.both)
  assert(counts.eitherBeyondPrior <= counts.either && counts.either <= counts.menus &&
    counts.rdAtLeast16 <= counts.rd && counts.hqAtLeast16 <= counts.hq &&
    counts.mixedIceAges <= counts.olderIce && counts.olderIce <= counts.unknownIce &&
    counts.unknownIce <= counts.menus && counts.menus <= counts.voluntary && counts.voluntary <= counts.runnerRows)
  return counts
}

if (import.meta.main) {
  const [root, flag, ...extra] = process.argv.slice(2)
  assert(root && !extra.length && (flag === undefined || flag === '--frames'), 'Expected ROOT [--frames]')
  const a = await measure(root, 'a', !!flag), b = await measure(root, 'b', !!flag)
  const all = totals()
  for (const k of Object.keys(all) as (keyof Counts)[]) all[k] = a[k] + b[k]
  console.log(JSON.stringify({ pins, a, b, all }))
}
