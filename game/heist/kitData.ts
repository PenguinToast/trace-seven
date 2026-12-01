/** Measure the difference each legal kit makes on the SAME finale. At
 * decision time only briefing features and the candidate's label are used. */
import { choices, brief, legalKit } from './expertMeta.ts'
import { prepared } from './expertData.ts'
import { plan, play } from './raidBench.ts'
import { control, systemIds } from './systems.ts'
import { runnerIds, signatures, type Heist } from './model.ts'
import { corps } from './plans.ts'

export function kitFeatures(h: Heist) {
  const systems = control(h)
  const flags = (ids: readonly string[], value?: string) => ids.map(k => Number(k === value))
  return [
    1, Number(h.security >= 3),
    ...flags(runnerIds, h.runner), ...flags(Object.keys(corps), h.corp),
    ...flags(Object.values(corps).flatMap(c => c.plans), h.dossier?.plan),
    ...flags(['barrier', 'code gate', 'sentry'], h.dossier?.ice),
    ...flags(signatures, h.signature),
    ...systemIds.map(k => Number(systems.runner.includes(k))),
    ...systemIds.map(k => Number(systems.corp.includes(k))),
    Number(h.scouts?.hq !== undefined && h.scouts.hq !== null),
    Number(h.scouts?.rd !== undefined && h.scouts.rd !== null),
    Number(h.payload === 'sell'), Number(h.response === 2),
    h.loot.length / 2, h.caches / 2,
  ]
}

export function kits(h: Heist) {
  return choices(brief(h)).map(a => ({
    label: a.label, h: legalKit({ ...h, gear: a.gear, sideboard: a.sideboard }),
  }))
}

export type KitModel = { version: number; threshold: number; weights: Record<string, number[]> }

export function chooseKit(h: Heist, model: KitModel) {
  const candidates = kits(h), x = kitFeatures(h)
  if (model.version !== 1 || !Number.isFinite(model.threshold)) throw Error('Incompatible kit model')
  let top = candidates[0], best = model.threshold
  for (const [label, weights] of Object.entries(model.weights)) {
    const candidate = candidates.find(c => c.label === label)
    if (!candidate) continue
    if (weights.length !== x.length || !weights.every(Number.isFinite)) throw Error('Incompatible kit features')
    const predicted = weights.reduce((sum, w, j) => sum + w * x[j], 0)
    if (predicted > best) { top = candidate; best = predicted }
  }
  return top
}

if (process.argv[1]?.endsWith('/kitData.ts')) {
  const [prefix, count, start = '0'] = process.argv.slice(2)
  if (!prefix || ![+count, +start].every(Number.isSafeInteger) || +count < 1 || +start < 0)
    throw Error('Usage: kitData.ts prefix count [start]')
  for (let i = +start; i < +start + +count; i++) for (const tier of [1, 4] as const) {
    const { h, seed } = plan(prefix, i, tier), ready = prepared(h, seed)
    if (!ready) continue
    const candidates = kits(ready)
    const outcomes = Object.fromEntries(candidates.map(c => [c.label, Number(play(c.h, seed).winner === 'runner')]))
    console.log(JSON.stringify({ group: seed, tier, x: kitFeatures(ready), outcomes }))
  }
}
