/** Paired self-play. The pilots see only their own seats. See bench/heist-results.md. */
import { createHash } from 'node:crypto'
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import type { Side } from '../types.ts'
import { bank, emptyCollection, ended, firstHeist, heistLevel, maxSecurity, nextHeist, nextRule,
  offers, signatures, souvenirs, type Collection, type Heist } from './model.ts'
import { heistDeal } from './setup.ts'

const [mode = 'heists', prefix = 'heist', n = '4', start = '0'] = process.argv.slice(2)
const count = Number(n), offset = Number(start)
if (!['heists', 'hq', 'first', 'collect'].includes(mode) || !Number.isSafeInteger(count) || count < 1 ||
    !Number.isSafeInteger(offset) || offset < 0)
  throw Error('usage: heist/bench.ts heists|hq|first|collect seed-prefix count [offset]')
const pilot = process.env.RUNNER ?? 'hard'
if (pilot !== 'hard' && pilot !== 'medium') throw Error('Unknown Runner pilot')
const runnerLevel = pilot === 'hard' ? 2 : 1
type Policy = 'extract' | 'push'
const planner = (seed: string) => createHash('sha256').update('planner/' + seed).digest()
const firstJob = (i: number, seed: string) => i === 1 || planner(seed)[0] % 2 ? 'warehouse' : 'lab'

function play(h: Heist, seed: string, policy: Policy) {
  const { corp, runner, setup } = heistDeal(h, seed)
  const latest = h.loot.at(-1)
  if (process.env.RANDOM_LOOT === '1' && latest)
    setup.runner!.hand = setup.runner!.hand!.filter(id => id !== latest)
  const g = new Match(seed + '/' + h.job, corp, runner, { setup, heist: h })
  const memories: Record<Side, Memory> = { runner: {}, corp: {} }
  const played = new Set<string>()
  let steps = 0, decisions = 0, offered = false
  const tag = [seed, h.signature, h.security, h.rule, h.first, policy, h.job].join(',')
  while (!g.winner) {
    if (++steps > 4000) throw Error('Possible stall: ' + tag)
    const side = g.actingSeat, v = g.project(side)
    const branch = side === 'runner' && v.actions.find(a => a.mode === policy)
    if (branch) offered = true
    const key = branch ? branch.key : choose(v, side === 'runner' ? runnerLevel : heistLevel(h), memories[side])
    const a = v.actions.find(item => item.key === key)!
    if (side === 'runner') {
      if (a.kind === 'play' && a.id) played.add(a.id)
      if (v.actions.length > 1) decisions++
    }
    if (process.env.TRACE === tag) console.error(g.turn, side, v[side].credits, v[side].hand.length, a.label)
    g.apply(side, key)
  }
  const final = g.project('runner').heist!
  const heist = { ...h, bonus: final.bonus, intel: [...new Set([...h.intel, ...final.intel])] }
  if (mode !== 'collect')
    console.log([tag, h.loot.join('/'), +(g.winner === 'runner'), +(g.reason === 'Flatline'), g.turn, decisions,
      +offered, +final.bonus, +played.has(h.signature), latest ? +played.has(latest) : '', heist.intel.length].join(','))
  return { winner: g.winner, reason: g.reason, heist }
}

function attempt(h: Heist, seed: string, policy: Policy, collection?: Collection) {
  const rolls = planner(seed)
  for (;;) {
    // Collectors risk the job only if the bonus is the only new card on offer.
    const unknown = (id: string) => !collection?.unlocked.includes(id)
    if (collection && h.job !== 'hq')
      policy = h.bonusCard && unknown(h.bonusCard) && !offers(h).some(unknown) ? 'push' : 'extract'
    // Isolate headquarters scaling with identical prep results across levels.
    const outcome = mode === 'hq' && h.job !== 'hq'
      ? { winner: process.env.NO_LOOT === '1' ? 'corp' as const : 'runner' as const, reason: '', heist: h }
      : play(h, seed, policy)
    if (ended(outcome)) return outcome
    h = outcome.heist
    const options = offers(h)
    const pool = collection && options.some(unknown) ? options.filter(unknown) : options
    const pick = h.bonus ? h.bonusCard : pool[rolls[h.stage] % pool.length]
    h = nextHeist(h, outcome.winner === 'runner' ? pick : undefined)
  }
}

function collect(prefix: string) {
  let c = emptyCollection
  for (let i = 1; i <= 60; i++) {
    const seed = prefix + '/' + i
    const signature = c.unlocked.at(-1)!
    const first = firstJob(i, seed)
    const h = firstHeist(signature, maxSecurity(c), nextRule(i), first, i)
    const result = attempt(h, seed, 'extract', c)
    c = bank(c, result, souvenirs(c, result.heist)[0])
    console.log([prefix, i, signature, h.security, +(result.winner === 'runner'), c.unlocked.length].join(','))
    if (c.unlocked.length === signatures.length) break
  }
}

console.log(mode === 'collect' ? 'profile,attempt,signature,security,won,unlocked'
  : 'seed,signature,security,rule,first,policy,job,loot,won,flatline,turns,choices,offered,bonus,signaturePlayed,latestPlayed,intel')
for (let i = offset; i < offset + count; i++) {
  const seed = prefix + '/' + i
  if (mode === 'collect') {
    collect(seed)
    continue
  }
  const number = mode === 'first' ? 1 : i + 2
  const first = firstJob(number, seed)
  for (const signature of mode === 'first' ? ['jailbreak'] : signatures) {
    for (const security of [1, 2, 3] as const) {
      if (mode === 'first' && security > 1) continue
      const rules = mode === 'hq' && security > 1 ? ['subsidy', 'surveillance'] as const : [nextRule(number)]
      for (const rule of rules) {
        const h = firstHeist(signature, security, rule, first, number)
        attempt(h, seed, 'extract')
        if (mode === 'heists') attempt(h, seed, 'push')
      }
    }
  }
}
