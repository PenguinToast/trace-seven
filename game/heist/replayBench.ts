/** Resample later chance on the same lost Security I finales, including across policy revisions. */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { expert, standard, counters } from '../ai/simulation/expert.ts'
import { equip, prepare, route } from './campaignBench.ts'
import { equipmentFor } from './kits.ts'
import { heistLevel, nextHeist, raid, type Heist } from './model.ts'
import { plan, play } from './raidBench.ts'
import { heistDeal } from './setup.ts'

type Case = { seed: string; h: Heist; turns: number }

// Collect deals under one fixed policy. The resulting JSONL contains only
// generated heist configurations. Do not collect again under the new pilot:
// changes in prep would select a different population and different gear.
function collect(prefix: string, count: number, start: number) {
  for (let i = start; i < start + count; i++) {
    const { h: map, seed } = plan(prefix, i, 1)
    const [a, b] = route(map, true)
    let h: Heist = { ...map, first: a.job, job: a.job }
    while (h.job !== 'hq') {
      const end = play(prepare(h), seed)
      if (end.reason === 'Flatline') break
      h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, b.job)
    }
    if (h.job !== 'hq') continue
    const ready = equip(h, true, false)
    // play() canonicalizes gear order before generating the opening deal.
    ready.gear = equipmentFor(ready).filter(id => ready.gear!.includes(id))
    const end = play(ready, seed)
    if (end.winner !== 'runner')
      console.log(JSON.stringify({ seed, h: ready, turns: end.turns } satisfies Case))
  }
}

function replay({ seed, h }: Case, sample: number, search = false) {
  const { corp, runner, setup } = heistDeal(h, seed)
  const g = new Match(seed + '/hq', corp, runner, { heist: h, setup })
  const memories: Record<'runner' | 'corp', Memory> = { runner: {}, corp: {} }
  const runnerPilot = search && expert('runner', standard, counters(), { scouts: h.scouts, dossier: h.dossier, security: h.security })
  let shifted = false, k = 0
  for (let steps = 0; !g.winner; steps++) {
    if (steps >= 4000) throw Error('Replay stalled on ' + seed)
    const side = g.actingSeat, view = g.project(side)
    if (sample && !shifted && side === 'runner' && view.phase === 'action') {
      // Keep the deal, mulligan and first Corp turn intact. Random draws
      // from the existing stack order stay fixed. Offset future random
      // choices (HQ, random damage, reshuffles) and preserve disclosure.
      const normal = g.random.bind(g)
      g.random = n => {
        const offset = createHash('sha256').update(seed + '/future/' + sample + '/' + k++).digest().readUInt32BE()
        return (normal(n) + offset % n) % n
      }
      shifted = true
    }
    const key = side === 'runner' && runnerPilot ? runnerPilot(view, memories.runner) :
      choose(view, side === 'runner' ? 2 : heistLevel(h), memories[side])
    g.apply(side, key)
  }
  return { win: g.winner === 'runner', turns: g.turn, reason: g.reason }
}

const [mode, param, size, offset] = process.argv.slice(2)
const positive = (n: number) => Number.isSafeInteger(n) && n > 0
if (mode === '--collect' && param && positive(Number(size)) && positive(Number(offset ?? 0) + 1)) {
  collect(param, Number(size), Number(offset ?? 0))
} else if ((mode === '--replay' || mode === '--expert') && positive(Number(param))) {
  for (const line of readFileSync(0, 'utf8').split('\n')) {
    if (!line.trim()) continue
    const c: Case = JSON.parse(line)
    if (c.h.job !== 'hq' || c.h.security !== 1 || typeof c.seed !== 'string') throw Error('Expected a Security I finale')
    const original = replay(c, 0, mode === '--expert')
    const trials = Array.from({ length: Number(param) }, (_, i) => Number(replay(c, i + 1, mode === '--expert').win))
    console.log(JSON.stringify({ seed: c.seed, original, baselineTurns: c.turns, trials: trials.join('') }))
  }
} else {
  throw Error('Usage: replayBench.ts --collect prefix count [offset] | --replay samples < cases.jsonl | --expert samples < cases.jsonl')
}
