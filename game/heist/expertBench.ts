/** Paired, seed-grouped benchmark. Actual deals are owned by the harness.
 * Both search controllers receive projected views and their own memories. */
import { parseArgs } from 'node:util'
import { readFileSync } from 'node:fs'
import { choose, type Memory } from '../ai.ts'
import type { Match } from '../engine.ts'
import type { Side } from '../types.ts'
import { expert, standard, counters, remotePilot, type Config } from '../ai/simulation/expert.ts'
import type { Net } from '../ai/simulation/models.ts'
import type { Ranker } from '../ai/simulation/proposals.ts'
import { pilot, stats } from '../ai/simulation/search.ts'
import { chooseKit, type KitModel } from './kitData.ts'
import { strategic } from './expertMeta.ts'
import { plan } from './raidBench.ts'
import { responseFor } from './response.ts'
import { prepared, finale, spar } from './expertData.ts'
import type { Heist } from './model.ts'

const arms = ['stock', 'expanded', 'ranked', 'hybrid', 'diverse', 'ready', 'confirm', 'informed', 'long', 'longranked', 'reads', 'legacy', 'heuristic', 'value', 'belief', 'plans', 'corp', 'both', 'meta', 'combined', 'kit', 'kitplans'] as const
type Arm = typeof arms[number]
export function evaluate(g: Match, arm: Arm, config: Config, ready?: Heist) {
  const rm: Memory = {}, cm: Memory = {}
  const r = counters(), c = counters(), old = stats()
  const response = arm === 'informed' && ready ? responseFor(ready) : undefined
  const mode = arm === 'longranked' ? 'ranked' : arm
  const proposal = mode === 'expanded' || mode === 'ranked' || mode === 'hybrid' || mode === 'diverse'
    ? { mode, model: config.proposal?.model } as const : undefined
  const runner = arm === 'reads' ? remotePilot() : arm === 'legacy' ? pilot({ worlds: 6, width: 4, threshold: 1.5, reply: true, support: .67 }, old) :
    arm === 'stock' || arm === 'corp' || arm === 'meta' || arm === 'kit' ? undefined :
    expert('runner', {
      ...config, proposal, inferOpening: arm === 'informed', confirm: arm === 'confirm', runnerModel: arm === 'ready' ? config.runnerModel : undefined,
      deepOpening: arm === 'long' || arm === 'longranked', plans: !['heuristic', 'value', 'belief'].includes(arm),
      beliefs: !['heuristic', 'value'].includes(arm), learned: arm !== 'heuristic',
    }, r, ready && { dossier: ready.dossier, scouts: ready.scouts, security: ready.security,
      responseTarget: response?.triggered ? response.target : undefined })
  const corp = arm === 'corp' || arm === 'both' ? expert('corp', config, c, ready && { security: ready.security }) : undefined
  for (let moves = 0; !g.winner; moves++) {
    if (moves >= 4000) throw Error('Match stalled')
    const side: Side = g.actingSeat, view = g.project(side)
    const fn = side === 'runner' ? runner : corp
    const m = side === 'runner' ? rm : cm
    g.apply(side, fn ? fn(view, m) : choose(view, 2, m))
  }
  if (arm === 'legacy') Object.assign(r, { windows: old.turns, searched: old.searched,
    branches: old.simulations, changed: old.changed, delays: old.delays })
  return { win: Number(g.winner === 'runner'), reason: g.reason, turn: g.turn, r, c }
}

if (process.argv[1]?.endsWith('/expertBench.ts')) {
  const { values: v } = parseArgs({ options: {
    prefix: { type: 'string' }, cases: { type: 'boolean' }, explain: { type: 'boolean' }, start: { type: 'string', default: '0' }, count: { type: 'string' },
    worlds: { type: 'string', default: String(standard.worlds) }, width: { type: 'string', default: String(standard.width) },
    margin: { type: 'string', default: String(standard.margin) }, support: { type: 'string', default: String(standard.support) },
    'ready-model': { type: 'string' }, ranker: { type: 'string' }, 'kit-model': { type: 'string' }, arms: { type: 'string', default: 'stock,plans,corp,both' }, modes: { type: 'string', default: 'I,IV' },
  } })
  const config: Config = { ...standard, explain: v.explain, worlds: +v.worlds, width: +v.width, margin: +v.margin, support: +v.support }
  const n = Number(v.count ?? (v.cases ? 1 : 0)), start = +v.start
  const chosen = v.arms.split(',') as Arm[], modes = v.modes.split(',')
  if (!!v.prefix === !!v.cases || ![n, start, config.width, config.worlds].every(Number.isSafeInteger) || n < 1 || start < 0 ||
      config.width < 2 || config.worlds < 1 || ![config.margin, config.support].every(z => z >= 0 && z <= 1) ||
      !chosen.every(a => arms.includes(a)) || !modes.every(m => ['I', 'II', 'III', 'IV', 'faction', 'advanced'].includes(m)))
    throw Error('Usage: expertBench.ts --prefix name --count N [--start N] [--arms stock,plans,corp,both] [--modes I,IV,faction,advanced]')
  if (chosen.some(a => a === 'ranked' || a === 'hybrid' || a === 'longranked' || a === 'diverse')) {
    if (!v.ranker) throw Error('Use --ranker PATH for learned proposals')
    config.proposal = { mode: 'ranked', model: JSON.parse(readFileSync(v.ranker, 'utf8')) as Ranker }
  }
  if (chosen.includes('ready')) {
    if (!v['ready-model']) throw Error('Use --ready-model PATH for the card-aware Runner value model')
    const value = JSON.parse(readFileSync(v['ready-model'], 'utf8')) as { version: number; runner: Net }
    if (value.version !== 1 || !value.runner) throw Error('Incompatible Runner value model')
    config.runnerModel = value.runner
  }
  const learnKit = chosen.some(a => a === 'kit' || a === 'kitplans')
  if (learnKit && (!v['kit-model'] || v.cases)) throw Error('Kit arms require --kit-model PATH and fresh heists')
  const kitModel = learnKit ? JSON.parse(readFileSync(v['kit-model']!, 'utf8')) as KitModel : undefined
  if (v.cases) {
    if (chosen.some(a => a === 'meta' || a === 'combined') || v.count || start)
      throw Error('Frozen finales have no prep choices. Supply only finalist arms and a file on stdin.')
    for (const line of readFileSync(0, 'utf8').split('\n').filter(Boolean)) {
      const { h, seed } = JSON.parse(line) as { h: Heist; seed: string }
      if (h?.job !== 'hq' || typeof seed !== 'string') throw Error('Expected frozen finale')
      for (const arm of chosen) {
        const g = finale(h, seed)
        console.log(JSON.stringify({ group: seed, mode: 'frozen-' + h.security, arm,
          runner: g.runner.identity.id, corp: g.corp.identity.id, ...evaluate(g, arm, config, h) }))
      }
    }
  } else for (let i = start; i < start + n; i++) for (const mode of modes) {
    const level = ({ I: 1, II: 2, III: 3, IV: 4 } as const)[mode as 'I' | 'II' | 'III' | 'IV']
    const isHeist = !!level
    const { h, seed } = plan(v.prefix!, i, level ?? 1)
    const ready = isHeist && prepared(h, seed) || undefined
    const alt = isHeist && chosen.some(a => a === 'meta' || a === 'combined') ? strategic(h, seed, config.worlds) : undefined
    const fitted = ready && kitModel ? chooseKit(ready, kitModel) : undefined
    for (const arm of chosen) {
      const fit = arm === 'kit' || arm === 'kitplans'
      const meta = arm === 'meta' || arm === 'combined'
      if ((meta || fit) && !isHeist) continue
      const kit = fit ? fitted?.h : meta ? alt?.ready : ready
      const g = isHeist ? kit && finale(kit, seed) : spar(v.prefix!, i, mode)
      const row = g ? evaluate(g, arm, config, kit) :
        { win: 0, reason: 'prep', turn: 0, r: counters(), c: counters() }
      console.log(JSON.stringify({ group: seed, mode, arm, runner: g?.runner.identity.id ?? h.runner,
        corp: g?.corp.identity.id ?? h.corp, trace: meta ? alt?.trace : undefined, kit: fit ? fitted?.label : undefined, ...row }))
    }
  }
}
