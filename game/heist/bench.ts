import { central } from '../engine/state.ts'
/** Paired self-play. The pilots see only their own seats. See bench/heist-results.md. */
import { createHash } from 'node:crypto'
import { choose, type Memory } from '../ai.ts'
import { cards } from '../catalog.ts'
import { Match } from '../engine.ts'
import type { Side } from '../types.ts'
import { bank, emptyCollection, ended, firstHeist, heistLevel, maxSecurity, nextHeist, nextRule,
  offers, signatures, souvenirs, type Collection, type Heist } from './model.ts'
import { heistDeal, report, scout } from './setup.ts'
import { equipmentFor, kitFor, presets, runnerFor, runnerIds, validGear } from './kits.ts'
import { corps, type CorpKey, type IceClass } from './plans.ts'
import { profile } from './corp.ts'

const [mode = 'heists', prefix = 'heist', n = '4', start = '0'] = process.argv.slice(2)
const count = Number(n), offset = Number(start)
if (!['heists', 'hq', 'first', 'collect', 'refit', 'gear', 'tactics'].includes(mode) || !Number.isSafeInteger(count) || count < 1 ||
    !Number.isSafeInteger(offset) || offset < 0)
  throw Error('usage: heist/bench.ts heists|hq|first|collect|refit|gear|tactics seed-prefix count [offset]')
const pilot = process.env.RUNNER ?? 'hard'
if (pilot !== 'hard' && pilot !== 'medium') throw Error('Unknown Runner pilot')
const runnerLevel = pilot === 'hard' ? 2 : 1
const faction = process.env.FACTION ?? 'criminal'
const corp = (process.env.CORP ?? 'jinteki') as CorpKey
if (!Object.hasOwn(corps, corp) || (faction !== 'all' && !runnerIds.some(id => id === faction)))
  throw Error('Unknown faction')
function roster(h: Heist, seed: string): Heist {
  const runner = runnerIds.find(id => id === faction) ?? runnerIds[planner(seed)[4] % runnerIds.length]
  return { ...h, runner, corp }
}
const breakerFor = (h: Heist, ice: IceClass) => runnerFor(h).breakers[['barrier', 'code gate', 'sentry'].indexOf(ice)]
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
  const agendaSupport = new Set<string>()
  const damageSources = new Set<string>()
  let peakRemotes = 0, sabotage = 0, archiveAgenda = false
  const lines = { hqAccess: 0, rdAccess: 0, archiveRuns: 0, eventRuns: 0, sigRuns: 0,
    wakeCounters: 0, clicksRefunded: 0, iceTrashed: 0, replaced: 0 }
  let at = 0
  let steps = 0, decisions = 0, offered = false
  const tag = [seed, h.signature, h.security, h.rule, h.first, policy, h.job].join(',')
  while (!g.winner) {
    if (++steps > 4000) throw Error('Possible stall: ' + tag)
    const side = g.actingSeat, v = g.project(side)
    const branch = side === 'runner' && v.actions.find(a => a.mode === policy)
    if (branch) offered = true
    const key = branch ? branch.key : choose(v, side === 'runner' ? runnerLevel : heistLevel(h), memories[side])
    const a = v.actions.find(item => item.key === key)!
    if (side === 'runner' && v.actions.length > 1) decisions++
    if (side === 'runner' && v.focus?.id === 'wake_implant_v2a_jrj' && a.kind === 'choice' && v.run?.server === 'rd')
      lines.wakeCounters += v.actions.indexOf(a)
    if (side === 'runner' && v.focus?.id === 'pichacao' && a.answer) lines.clicksRefunded++
    if (process.env.TRACE === tag) console.error(g.turn, side, v[side].credits, v[side].hand.length, a.label)
    const scored = g.runner.scored.length
    g.apply(side, key)
    if (mode === 'gear' || mode === 'tactics') {
      if (side === 'runner' && v.focus?.id === 'cacophony' && a.answer === true) sabotage++
      if (v.run?.server === 'archives' && g.runner.scored.slice(scored).some(p => p.card.type === 'agenda'))
        archiveAgenda = true
      continue
    }
    // Private observations are only for scoring the trial, never for choose().
    peakRemotes = Math.max(peakRemotes, g.servers.filter(s => !central(s.id) && s.root.length).length)
    for (const { uid, source } of g.resources.advancements('omni') ?? []) {
      if (!source || source === 'pool' || !source.id) continue
      if ([...g.installed('corp'), ...g.corp.scored].some(p => p.uid === uid && p.card.type === 'agenda'))
        agendaSupport.add(source.id)
    }
    // Count accesses and declared runs, including redirected and stopped runs.
    // The event window repeats older entries. Only this step's log rows are new.
    const report = g.transcript.project('runner')
    for (const event of report.events ?? []) {
      if (event.at <= at) continue
      if (event.kind === 'damage' && event.source) damageSources.add(event.source)
      if ((event.kind === 'play' || event.kind === 'install') && event.id && event.side === 'runner')
        played.add(event.id)
      if (event.kind === 'trash' && event.zone === 'installed' && cards[event.id ?? '']?.type === 'ice')
        lines.iceTrashed++
      if (event.kind !== 'run') continue
      if (report.log.at(event.at - report.logCount - 1)?.includes('Bankhar replaces')) lines.replaced++
      if (event.access?.from === 'hq') lines.hqAccess++
      if (event.access?.from === 'rd') lines.rdAccess++
      if (event.start?.server === 'archives') lines.archiveRuns++
      if (event.start?.sourceId === h.signature) lines.sigRuns++
      if (event.start?.sourceId && cards[event.start.sourceId]?.type === 'event') lines.eventRuns++
    }
    at = report.logCount
  }
  const final = g.project('runner').heist!
  const learned = final.scouted?.length ? report(h, seed, final.scouted) : {}
  const heist = { ...h, ...learned, bonus: final.bonus, intel: [...new Set([...h.intel, ...final.intel])] }
  if (mode !== 'collect' && mode !== 'refit' && mode !== 'gear' && mode !== 'tactics') {
    const { plan, ice } = profile(seed, h.corp)
    console.log([tag, h.loot.join('/'), +(g.winner === 'runner'), +(g.winCondition === 'flatline'), g.turn, decisions,
      +offered, +final.bonus, +played.has(h.signature), latest ? +played.has(latest) : '', heist.intel.length,
      +kitFor(h, h.focus ?? h.signature).support.some(id => played.has(id)), ...Object.values(lines),
      g.runner.scored.filter(p => p.id === 'jeitinho').length, Object.keys(heist.scouts ?? {}).length,
      plan, ice, peakRemotes, [...agendaSupport].join('/'), [...damageSources].join('/')].join(','))
  }
  return { winner: g.winner, winCondition: g.winCondition, reason: g.reason, heist, turns: g.turn, sabotage, archiveAgenda }
}

function attempt(h: Heist, seed: string, policy: Policy, collection?: Collection) {
  const rolls = planner(seed)
  h = roster(h, seed)
  for (;;) {
    // Collectors risk the job only if the bonus is the only new card on offer.
    const unknown = (id: string) => !collection?.unlocked.includes(id)
    if (collection && h.job !== 'hq')
      policy = h.bonusCard && unknown(h.bonusCard) && !offers(h).some(unknown) ? 'push' : 'extract'
    if (h.job === 'hq') {
      // The isolated finale assumes both reports. Full heists use only
      // earned intel, falling back to the default pair if R&D wasn't breached.
      if (mode === 'hq') h = { ...h, ...report(h, seed, ['hq', 'rd']) }
      const { ice, plan } = h.dossier ?? {}
      if (plan === 'assets') h.sideboard = presets(h).denial
      if (plan === 'damage') h.sideboard = presets(h).protection
      if (ice) {
        const breaker = breakerFor(h, ice)
        const tool = plan === 'assets' ? 'cacophony'
          : ice === 'barrier' || plan === 'rush' ? 'k2cp_turbine' : 'dreamnet'
        h = { ...h, gear: [breaker, tool] }
      }
    }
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

// Compare two legal pickups and their kits on the same finale. Assume both
// objectives and the lab cache, so both reports are known before the choice.
function refit(seed: string, i: number) {
  const start: Heist = { ...firstHeist('chisel', 2, nextRule(i), 'warehouse', 10), edition: 2 }
  const lab = { ...nextHeist(start, offers(start)[0]), bonus: true }
  const scouts = scout(lab, seed, ['hq', 'rd'])
  for (const reward of ['docklands_pass', 'conduit']) {
    if (!offers(lab).includes(reward)) throw Error('Missing refit option')
    for (const focus of [start.signature, reward]) {
      const result = play({ ...nextHeist(lab, reward, focus), scouts }, seed, 'extract')
      console.log([seed, lab.rule, scouts.hq, scouts.rd, reward, focus, +(result.winner === 'runner')].join(','))
    }
  }
}

// Freeze the signature, two earned picks, public rule and Corp shuffle,
// then try every pair. No hidden deal information is input to the planner.
function compareGear(seed: string, i: number) {
  const rolls = planner(seed)
  const security = process.env.SECURITY === '2' ? 2 : process.env.SECURITY === '1' ? 1 : 3
  const signature = signatures[rolls[3] % signatures.length]
  let h = roster(firstHeist(signature, security, nextRule(i), firstJob(i + 2, seed), i + 2), seed)
  for (const pick of [rolls[1], rolls[2]]) h = nextHeist(h, offers(h)[pick % 2])
  h = { ...h, ...report(h, seed, ['hq', 'rd']) }
  if (process.env.ICE && process.env.ICE !== h.dossier!.ice) return
  if (process.env.PLAN && process.env.PLAN !== h.dossier!.plan) return
  if (mode === 'tactics') {
    const { plan, ice } = h.dossier!
    const breaker = breakerFor(h, ice!)
    for (const tool of runnerFor(h).tools) for (const [preset, sideboard] of Object.entries(presets(h))) {
      const outcome = play({ ...h, gear: [breaker, tool], sideboard }, seed, 'extract')
      console.log([seed, h.runner, h.corp, signature, security, h.rule, plan, ice, tool, preset,
        +(outcome.winner === 'runner'), +(outcome.winCondition === 'flatline'), outcome.turns].join(','))
    }
    return
  }
  const equipment = equipmentFor(h)
  for (const [j, first] of equipment.entries()) {
    for (const second of equipment.slice(j + 1)) {
      const gear = [first, second]
      if (!validGear(gear, h)) continue
      const result = play({ ...h, gear }, seed, 'extract')
      console.log([seed, signature, security, h.rule, h.loot.join('/'), h.dossier!.plan,
        h.dossier!.ice, h.scouts!.hq, h.scouts!.rd, gear.join('/'), +(result.winner === 'runner'),
        +(result.winCondition === 'flatline'), result.turns, result.sabotage, +result.archiveAgenda].join(','))
    }
  }
}

console.log(mode === 'tactics' ? 'seed,runner,corp,signature,security,rule,plan,ice,tool,preset,won,flatline,turns'
  : mode === 'gear' ? 'seed,signature,security,rule,loot,plan,ice,hq,rd,gear,won,flatline,turns,sabotage,archiveAgenda'
  : mode === 'refit' ? 'seed,rule,hq,rd,reward,focus,won' : mode === 'collect' ? 'profile,attempt,signature,security,won,unlocked'
  : 'seed,signature,security,rule,first,policy,job,loot,won,flatline,turns,choices,offered,bonus,signaturePlayed,latestPlayed,intel,supportPlayed,hqAccess,rdAccess,archiveRuns,eventRuns,sigRuns,wakeCounters,clicksRefunded,iceTrashed,replaced,jeitinho,scouted,plan,ice,peakRemotes,agendaSupport,damageSources')
for (let i = offset; i < offset + count; i++) {
  const seed = prefix + '/' + i
  if (mode === 'gear' || mode === 'tactics') {
    compareGear(seed, i)
    continue
  }
  if (mode === 'refit') {
    refit(seed, i)
    continue
  }
  if (mode === 'collect') {
    collect(seed)
    continue
  }
  const number = mode === 'first' ? 1 : i + 2
  const first = firstJob(number, seed)
  for (const signature of mode === 'first' ? [emptyCollection.unlocked[0]] : signatures) {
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
