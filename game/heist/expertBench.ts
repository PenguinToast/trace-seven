/** Paired, seed-grouped benchmark. Actual deals are owned by the harness.
 * Both search controllers receive projected views and their own memories. */
import { parseArgs } from 'node:util'
import { readFileSync } from 'node:fs'
import { choose, type Memory } from '../ai.ts'
import type { Match } from '../engine.ts'
import type { Side } from '../types.ts'
import { expert, standard, counters, type Config } from '../ai/simulation/expert.ts'
import { plan } from './raidBench.ts'
import { prepared, finale, spar } from './expertData.ts'
import type { Heist } from './model.ts'

const arms = ['stock', 'runner', 'corp', 'both'] as const
type Arm = typeof arms[number]
export function evaluate(g: Match, arm: Arm, config: Config, ready?: Heist) {
  const rm: Memory = {}, cm: Memory = {}
  const r = counters(), c = counters()
  const runner = arm === 'runner' || arm === 'both' ? expert('runner', config, r, ready && {
    dossier: ready.dossier, scouts: ready.scouts, security: ready.security,
  }) : undefined
  const corp = arm === 'corp' || arm === 'both' ? expert('corp', config, c, ready && { security: ready.security }) : undefined
  for (let moves = 0; !g.winner; moves++) {
    if (moves >= 4000) throw Error('Match stalled')
    const side: Side = g.actingSeat, view = g.project(side)
    const fn = side === 'runner' ? runner : corp
    const m = side === 'runner' ? rm : cm
    g.apply(side, fn ? fn(view, m) : choose(view, 2, m))
  }
  return { win: Number(g.winner === 'runner'), reason: g.reason, turn: g.turn, r, c }
}

if (process.argv[1]?.endsWith('/expertBench.ts')) {
  const { values: v } = parseArgs({ options: {
    prefix: { type: 'string' }, cases: { type: 'boolean' }, explain: { type: 'boolean' }, start: { type: 'string', default: '0' }, count: { type: 'string' },
    worlds: { type: 'string', default: String(standard.worlds) }, width: { type: 'string', default: String(standard.width) },
    margin: { type: 'string', default: String(standard.margin) }, support: { type: 'string', default: String(standard.support) },
    arms: { type: 'string', default: 'stock,runner,corp,both' }, modes: { type: 'string', default: 'I,IV' },
  } })
  const config = { ...standard, explain: v.explain, worlds: +v.worlds, width: +v.width, margin: +v.margin, support: +v.support }
  const n = Number(v.count ?? (v.cases ? 1 : 0)), start = +v.start
  const chosen = v.arms.split(',') as Arm[], modes = v.modes.split(',')
  if (!!v.prefix === !!v.cases || ![n, start, config.width, config.worlds].every(Number.isSafeInteger) || n < 1 || start < 0 ||
      config.width < 2 || config.worlds < 1 || ![config.margin, config.support].every(z => z >= 0 && z <= 1) ||
      !chosen.every(a => arms.includes(a)) || !modes.every(m => ['I', 'II', 'III', 'IV', 'faction', 'advanced'].includes(m)))
    throw Error('Usage: expertBench.ts --prefix name --count N [--start N] [--arms stock,runner,corp,both] [--modes I,IV,faction,advanced]')
  if (v.cases) {
    if (v.count || start)
      throw Error('Frozen finales are read from stdin. Omit --count and --start.')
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
    for (const arm of chosen) {
      const g = isHeist ? ready && finale(ready, seed) : spar(v.prefix!, i, mode)
      const row = g ? evaluate(g, arm, config, ready) :
        { win: 0, reason: 'prep', turn: 0, r: counters(), c: counters() }
      console.log(JSON.stringify({ group: seed, mode, arm, runner: g?.runner.identity.id ?? h.runner,
        corp: g?.corp.identity.id ?? h.corp, ...row }))
    }
  }
}
