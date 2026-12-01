/** Matched complete attempts. The same seed and public map drive every arm. */
import { fit, plan, play } from './raidBench.ts'
import { equipmentFor, openerFor, pinOnly, poolFor, presets, runnerFor, startWith, validSideboard } from './kits.ts'
import { bank, challenge, emptyCollection, featuredSignature, maxSecurity, nextHeist, planHeist, raid, runnerIds, supplyFor,
  signatures, souvenirs, validCollection, type Collection, type Heist, type Site } from './model.ts'
import { drawCorp, profile } from './corp.ts'
import { corps, pairedCentrals } from './plans.ts'
import { control } from './systems.ts'

// Human-readable strategies chosen on earlier, separate development deals.
// Both routes obey the same restrictions as the player.
export function route(h: Heist, prioritize: boolean) {
  const order = ['warehouse', 'evidence', 'relay', 'lab']
  const rank = (a: Site, b: Site) => order.indexOf(a.job) - order.indexOf(b.job)
  const interest = (s: Site) => !prioritize ? 0 :
    Number(s.loot === 'docklands_pass') +
    Number(['express', 'switchboard', 'voltage'].includes(s.system))
  return [...h.sites!].sort((a, b) => interest(b) - interest(a) || rank(a, b)).slice(0, 2).sort(rank)
}

export function equip(h: Heist, adaptive: boolean, blind: boolean): Heist {
  const { ice, plan } = h.dossier ?? {}
  const boards = presets(h)
  const breaker = blind ? runnerFor(h).breakers[0] : fit(h).gear![0]
  let sideboard = boards.denial, tool = 'cacophony'
  if (adaptive) {
    const voltage = control(h).runner.includes('voltage')
    if (plan === 'damage') {
      sideboard = boards.protection
      tool = 'dreamnet'
    } else if (plan === 'rush') {
      sideboard = boards.pressure
      tool = voltage ? 'dreamnet' : 'k2cp_turbine'
    } else if (pairedCentrals(h)) {
      sideboard = boards.pressure
      tool = runnerFor(h).breakers[!ice || ice === 'barrier' ? 1 : 0]
    } else if (h.runner === 'criminal' && plan === 'blackout') {
      sideboard = boards.faction
    } else if (h.runner === 'anarch') {
      if (plan === 'skunkworks' || plan === 'paywall')
        sideboard = startWith(boards.faction, 'basilar_synthgland_2kvj')
      else if (plan === 'assets' || plan === 'demolition') sideboard = boards.faction
      if (ice === 'code gate' && !voltage && plan !== 'assets' && plan !== 'overwrite') {
        if (sideboard === boards.denial) sideboard = boards.faction
        tool = 'k2cp_turbine'
      }
    }
  }
  if (!equipmentFor(h).includes(tool)) tool = 'dreamnet'
  if (!validSideboard(sideboard, h)) {
    // Early careers have only their kit and earned pickups. Prefer a
    // run event for the first breach when the first raid brought back Swift.
    const pool = poolFor(h)
    const pin = ['bravado', 'jailbreak', 'tread_lightly'].find(id => pool.includes(id))
    sideboard = pin ? openerFor(h, pin) : boards.signature
  }
  return { ...h, sideboard, gear: [breaker, tool] }
}

export function prepare(h: Heist) {
  const prep = fit(h)
  if (h.job === 'warehouse' && h.attempt > 1) prep.sideboard = presets(h).pressure
  if (h.job === 'evidence' && h.signature === 'docklands_pass')
    prep.sideboard = startWith(presets(h).signature, 'tread_lightly')
  if (pinOnly(h) && h.stage === 2 && poolFor(h).includes('bravado'))
    prep.sideboard = openerFor(h, 'bravado')
  if (prep.sideboard && !validSideboard(prep.sideboard, h)) {
    // Relay's chosen spare stays useful before the Pressure preset unlocks.
    const chosen = prep.sideboard[0]
    prep.sideboard = poolFor(h).includes(chosen) ? openerFor(h, chosen) : presets(h).signature
  }
  return prep
}

type Strategy = { practiced?: boolean; prioritize?: boolean; adapt?: boolean; risk?: 'target' | 'job'; blind?: boolean; personal?: boolean; medium?: boolean }
const strategies: Record<string, Strategy> = {
  blind: { blind: true },
  fixed: {},
  personal: { personal: true },
  fixedTarget: { risk: 'target' },
  refit: { adapt: true },
  plan: { prioritize: true, adapt: true },
  targetFirst: { prioritize: true, adapt: true, risk: 'target' },
  jobFirst: { prioritize: true, adapt: true, risk: 'job' },
  medium: { prioritize: true, adapt: true, medium: true },
}

// Pair the training Warehouse with a later public route on the same seed.
// Always take the first two jobs in map order, then equip using real reports.
function openings(prefix: string, count: number, start: number) {
  console.log('seed,start,runner,corp,job,win1,bonus1,flat1,turn1,firstTarget,win2,bonus2,turn2,hq,win')
  type End = ReturnType<typeof play>
  const won = (end?: End) => Number(end?.winner === 'runner')
  const bonus = (end?: End) => Number(end?.winner === 'runner' && !!end.heist.bonus)
  const next = (end: End, job?: Heist['first']) =>
    nextHeist(end.heist, won(end) ? raid(end.heist)!.loot : undefined, undefined, job)
  for (let i = start; i < start + count; i++) {
    const { h, seed } = plan(prefix, i, 1)
    const intro = { ...planHeist('docklands_pass', 1, 1), ...supplyFor(emptyCollection), runner: h.runner, corp: h.corp }
    for (const [route, map] of [['intro', intro], ['later', h]] as const) {
      const [a, b] = map.sites!
      const first = play(prepare({ ...map, first: a.job, job: a.job }), seed)
      const second = first.reason !== 'Flatline' ? play(prepare(next(first, b.job)), seed) : undefined
      const finale = second && second.reason !== 'Flatline' ? play(equip(next(second), true, false), seed) : undefined
      console.log([i, route, h.runner, h.corp, a.job, won(first), bonus(first), Number(first.reason === 'Flatline'),
        first.turns, first.firstRun, won(second), bonus(second), second?.turns, Number(!!finale), won(finale)].join(','))
    }
  }
}

// The fixed finale ignores reports. The medium pilot makes every in-match
// decision at medium, including both raids. The practiced arm chooses a
// familiar kit up front, fixed per Runner on separate development deals.
const ladder: Record<string, Strategy> = {
  plan: { prioritize: true, adapt: true },
  practiced: { prioritize: true, adapt: true, practiced: true },
  fixed: { prioritize: true, blind: true },
  medium: { prioritize: true, adapt: true, medium: true },
}

function run(prefix: string, count: number, start: number, levels = false) {
  console.log('i,runner,corp,signature,plan,ice,level,strategy,first,second,skipped,stolen,loot,reports,branchable,targetFirst,' +
    'win,flat,exhausted,perfect,turns,hqTurns')
  for (let i = start; i < count + start; i++) {
    const { h: map, seed } = plan(prefix, i)
    const enemy = profile(seed, map.corp) // Reporting only. Never passed to the planner.
    for (const security of [1, 2, 3, 4] as const) {
      const cache = new Map<string, ReturnType<typeof play>>()
      function game(h: Heist, risk: Strategy['risk'], pilot: number) {
        const key = JSON.stringify([h, pilot])
        const normal = cache.get(key) ?? play(h, seed, undefined, pilot)
        cache.set(key, normal)
        if (!risk || !normal.forkable || normal.targetFirst === (risk === 'target')) return normal
        const alternate = cache.get(key + '!') ?? play(h, seed, risk, pilot)
        cache.set(key + '!', alternate)
        return alternate
      }
      for (const [name, s] of Object.entries(levels ? ladder : strategies)) {
        const start = s.practiced
          ? { ...planHeist(map.runner === 'anarch' ? 'swift' : 'docklands_pass', security, map.attempt), runner: map.runner, corp: map.corp }
          : map
        const [a, b] = route(start, !!s.prioritize)
        const c = start.sites!.find(site => site !== a && site !== b)!
        let h: Heist = { ...start, security, first: a.job, job: a.job }
        let turns = 0, branchable = 0, targetFirst = 0
        while (h.job !== 'hq') {
          const end = game(prepare(h), s.risk, levels && s.medium ? 1 : 2)
          turns += end.turns
          branchable += Number(end.forkable)
          targetFirst += Number(end.targetFirst)
          if (end.reason === 'Flatline') break
          h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, b.job)
        }
        const ready = h.job === 'hq' ? equip(h, !!s.adapt, !!s.blind) : undefined
        if (ready && s.personal) ready.sideboard = presets(h).faction
        const end = ready && game(ready, undefined, s.medium ? 1 : 2)
        const win = Number(end?.winner === 'runner')
        const flat = !end || end.reason === 'Flatline' ? h.stage : 0
        const hqTurns = end?.turns ?? 0
        console.log([i, h.runner, h.corp, h.signature, enemy.plan, enemy.ice, security, name,
          a.job, b.job, c.system, h.caches, h.loot.length, Number(!!h.dossier?.plan) + 2 * Number(!!h.dossier?.ice),
          branchable, targetFirst, win, flat, Number(end?.reason === 'R&D exhausted'),
          Number(win && security >= 3 && h.caches === 2), turns + hqTurns, hqTurns].join(','))
      }
    }
  }
}

function records(c: Collection) {
  const sig = Object.values(c.clears), pair = Object.values(c.records ?? {})
  return { sig: sig.length, pair: pair.length, ivSig: sig.filter(n => n === 4).length,
    ivPair: pair.filter(n => n === 4).length, perfect: c.perfect.length }
}

// Follow real collection suggestions. No accounts, saves or unlocks outside this process.
function careers(prefix: string, count: number, start: number) {
  console.log('i,policy,attempt,runner,corp,sig,level,winner,reason,where,turns,stolen,loot,' +
    'newCard,unlocked,security,perfect,ivSig,ivPair,pairs,signatures,progress')
  const kits = signatures.length, pairs = runnerIds.length * Object.keys(corps).length
  for (let i = start; i < start + count; i++) {
    const cache = new Map<string, ReturnType<typeof play>>()
    function trial(h: Heist, risk?: Strategy['risk']) {
      const key = JSON.stringify([h, risk])
      if (!cache.has(key)) cache.set(key, play(h, prefix + '/' + i + '/' + h.attempt, risk))
      return cache.get(key)!
    }
    for (const policy of ['hints', 'perfect', 'collector']) {
      let c = emptyCollection, last: Heist | undefined
      for (let attempt = 1; attempt <= 500; attempt++) {
        const full = c.unlocked.length === kits, before = records(c)
        const signature = featuredSignature(c)
        const chase = policy === 'perfect' && full && !c.perfect.includes(signature)
        const security = chase && before.ivSig === kits && before.ivPair === pairs ? 3 : maxSecurity(c)
        const map = { ...planHeist(signature, security, attempt), ...supplyFor(c) }
        if (last) map.runner = last.runner
        const suggestion = full && challenge(c, map)
        if (suggestion) map.runner = suggestion.runner
        const [a, b] = attempt === 1 ? map.sites! : route(map, true)
        map.corp = drawCorp(prefix + '/' + i + '/' + attempt, last?.corp)
        let h: Heist = { ...map, first: a.job, job: a.job }, turns = 0
        let end: ReturnType<typeof play>
        while (true) {
          if (h.job === 'hq') {
            end = trial(equip(h, true, false))
            break
          }
          const site = raid(h)!
          const need = !c.unlocked.includes(site.loot) && !souvenirs(c, h).length
          const risk = policy === 'collector' && need ? 'job'
            : chase && security >= 3 && h.caches === h.stage - 1 ? 'target' : undefined
          end = trial(prepare(h), risk)
          if (end.reason === 'Flatline') break
          turns += end.turns
          const take = end.winner === 'runner' ? site.loot : undefined
          // Divert to a locked card if neither raid on the planned route would unlock one.
          const divert = h.stage === 1 && !(take && need) && c.unlocked.includes(b.loot)
          const next = divert && map.sites!.find(s => s !== a && !c.unlocked.includes(s.loot))
          h = nextHeist(end.heist, take, undefined, (next || b).job)
        }
        const newCard = souvenirs(c, end.heist)[0]
        const saved = bank(c, end, newCard)
        if (!validCollection(saved) || saved.attempts !== attempt) throw Error('Invalid career ' + i)
        const r = records(saved), pair = h.runner + '/' + h.corp
        const progress = !!newCard || r.perfect > before.perfect ||
          saved.records?.[pair] !== c.records?.[pair] || saved.clears[signature] !== c.clears[signature]
        c = saved
        last = h
        console.log([i, policy, attempt, h.runner, h.corp, signature, security, end.winner, end.reason, h.job,
          turns + end.turns, h.caches, h.loot.length, newCard, c.unlocked.length, maxSecurity(c),
          r.perfect, r.ivSig, r.ivPair, r.pair, r.sig, Number(progress)].join(','))
        if (policy === 'collector' ? c.unlocked.length === kits
          : r.ivSig === kits && r.ivPair === pairs && r.perfect === kits) break
      }
    }
  }
}

if (process.argv[1]?.endsWith('/campaignBench.ts')) {
  const mode = process.argv[2]
  const [prefix, n, offset] = process.argv.slice(mode === '--careers' || mode === '--openings' || mode === '--ladder' ? 3 : 2)
  const count = Number(n), start = Number(offset ?? 0)
  if (!prefix || !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(start) || start < 0)
    throw Error('Usage: node heist/campaignBench.ts [--careers|--openings|--ladder] prefix count [offset]')
  if (mode === '--openings') openings(prefix, count, start)
  else if (mode === '--careers') careers(prefix, count, start)
  else run(prefix, count, start, mode === '--ladder')
}
