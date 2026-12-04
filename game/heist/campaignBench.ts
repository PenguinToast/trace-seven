/** Matched complete attempts. The same seed and public map drive every arm. */
import { fit, plan, play } from './raidBench.ts'
import { equipmentFor, openerFor, pinOnly, poolFor, presets, runnerFor, startWith, validSideboard } from './kits.ts'
import { bank, challenge, emptyCollection, featuredSignature, maxSecurity, nextHeist, planHeist, raid, raidCount, runnerIds, supplyFor,
  signatures, souvenirs, validCollection, type Collection, type Heist, type Site } from './model.ts'
import { drawOpponent, profile } from './corp.ts'
import { corps, pairedCentrals } from './plans.ts'
import { finalSites, nextChoices, routeChoices } from './routes.ts'
import { control } from './systems.ts'

// Results don't affect travel, so we can enumerate every legal path
// from public information before playing.
export function paths(h: Heist): Site[][] {
  return routeChoices(h).flatMap(site => {
    if (h.stage === raidCount(h)) return [[site]]
    const here = { ...h, job: site.job, first: h.stage === 1 ? site.job : h.first }
    return paths(nextHeist(here)).map(rest => [site, ...rest])
  })
}

// Human-readable strategies chosen on earlier, separate development deals.
// Both routes obey the same restrictions as the player.
export function route(h: Heist, prioritize: boolean, bonus?: (s: Site) => number) {
  const order: Record<Site['job'], number> = {
    warehouse: 1, evidence: 2, exchange: 3, relay: 4, vault: 5, lab: 6, switchyard: 7, skyhook: 8, sluice: 9,
  }
  const interest = (s: Site) => !prioritize ? 0 :
    Number(s.loot === 'docklands_pass') +
    Number(['express', 'switchboard', 'voltage'].includes(s.system))
  // Prefer attractive offers over job order.
  const score = (jobs: Site[]) => jobs.reduce((sum, site) =>
    sum + 24 * (interest(site) + (bonus?.(site) ?? 0)) - order[site.job], 0)
  return paths(h).sort((a, b) => score(b) - score(a) || order[a[0].job] - order[b[0].job])[0]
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
  if (pinOnly(h) && h.stage > 1 && poolFor(h).includes('bravado'))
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
// Always take the jobs in map order, then equip using real reports.
function openings(prefix: string, count: number, start: number) {
  console.log('seed,start,runner,corp,job,win1,bonus1,flat1,turn1,firstTarget,win2,bonus2,turn2,win3,bonus3,turn3,hq,win')
  type End = ReturnType<typeof play>
  const won = (end?: End) => Number(end?.winner === 'runner')
  const bonus = (end?: End) => Number(end?.winner === 'runner' && !!end.heist.bonus)
  const next = (end: End, job?: Heist['first']) =>
    nextHeist(end.heist, won(end) ? raid(end.heist)!.loot : undefined, undefined, job)
  for (let i = start; i < start + count; i++) {
    const { h, seed } = plan(prefix, i, 1)
    const intro: Heist = { ...planHeist('docklands_pass', 1, 1), ...supplyFor(emptyCollection), runner: 'criminal', corp: h.corp }
    for (const [route, map] of [['intro', intro], ['later', h]] as const) {
      const [a, b, c] = paths(map)[0]
      const first = play(prepare({ ...map, first: a.job, job: a.job }), seed)
      const second = first.winCondition !== 'flatline' ? play(prepare(next(first, b.job)), seed) : undefined
      const third = second && second.winCondition !== 'flatline' ? play(prepare(next(second, c.job)), seed) : undefined
      const finale = third && third.winCondition !== 'flatline' ? play(equip(next(third), true, false), seed) : undefined
      console.log([i, route, map.runner, h.corp, a.job, won(first), bonus(first), Number(first.winCondition === 'flatline'),
        first.turns, first.firstRun, won(second), bonus(second), second?.turns, won(third), bonus(third), third?.turns, Number(!!finale), won(finale)].join(','))
    }
  }
}

// Sample legal paths without offer preferences. Always taking the local
// line would exclude all three landmarks. Each 96 starts covers every pairing at I and IV.
function jobs(prefix: string, count: number, start: number) {
  console.log('i,level,runner,corp,starter,stage,job,system,firstRun,actions,turns,win,flat,pickup,bonus,scored,payout,hardware,upgrades')
  for (let i = start; i < start + count; i++) {
    const { h: map, seed, roll } = plan(prefix, i, Math.floor(i / (runnerIds.length * 4)) % 2 ? 4 : 1)
    const routes = paths(map)
    const path = routes[roll[10] % routes.length]
    let h: Heist = { ...map, first: path[0].job, job: path[0].job }
    for (;;) {
      const site = raid(h), systems = control(h)
      const end = play(site ? prepare(h) : equip(h, true, false), seed)
      const win = end.winner === 'runner', flat = end.winCondition === 'flatline'
      const pickup = win ? site?.loot : undefined
      console.log([i, h.security, h.runner, h.corp, h.signature, h.stage, site?.audit ? 'audit' : h.job, site?.system,
        end.firstRun, end.actions, end.turns, +win, +flat, pickup, Number(win && !!end.heist.bonus),
        Number(!!end.heist.systemScored), site?.audit ? end.heist.payload : '', systems.runner.join('|'), systems.corp.join('|')].join(','))
      if (!site || flat) break
      h = nextHeist(end.heist, pickup, undefined, path[h.stage]?.job)
    }
  }
}

// The fixed finale ignores reports. The medium pilot makes every in-match
// decision at medium, including every raid. The practiced arm chooses a
// familiar kit up front, fixed per Runner on separate development deals.
const ladder: Record<string, Strategy> = {
  plan: { prioritize: true, adapt: true },
  practiced: { prioritize: true, adapt: true, practiced: true },
  fixed: { prioritize: true, blind: true },
  medium: { prioritize: true, adapt: true, medium: true },
}

function run(prefix: string, count: number, start: number, levels = false) {
  console.log('i,runner,corp,signature,plan,ice,level,strategy,first,second,third,skipped,stolen,loot,reports,branchable,targetFirst,' +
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
        const jobs = route(start, !!s.prioritize)
        const [a, b, c] = jobs
        const skipped = finalSites({ ...start, job: b.job }).find(site => site.job !== c.job)!
        let h: Heist = { ...start, security, first: a.job, job: a.job }
        let turns = 0, branchable = 0, targetFirst = 0
        while (h.job !== 'hq') {
          const end = game(prepare(h), s.risk, levels && s.medium ? 1 : 2)
          turns += end.turns
          branchable += Number(end.forkable)
          targetFirst += Number(end.targetFirst)
          if (end.winCondition === 'flatline') break
          h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, jobs[h.stage]?.job)
        }
        const ready = h.job === 'hq' ? equip(h, !!s.adapt, !!s.blind) : undefined
        if (ready && s.personal) ready.sideboard = presets(h).faction
        const end = ready && game(ready, undefined, s.medium ? 1 : 2)
        const win = Number(end?.winner === 'runner')
        const flat = !end || end.winCondition === 'flatline' ? h.stage : 0
        const hqTurns = end?.turns ?? 0
        console.log([i, h.runner, h.corp, h.signature, enemy.plan, enemy.ice, security, name,
          a.job, b.job, c.job, skipped.system, h.caches, h.loot.length, Number(!!h.dossier?.plan) + 2 * Number(!!h.dossier?.ice),
          branchable, targetFirst, win, flat, Number(end?.winCondition === 'exhaustion'),
          Number(win && security >= 3 && h.caches === raidCount(h)), turns + hqTurns, hqTurns].join(','))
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
        const map = { ...planHeist(signature, security, c), ...supplyFor(c) }
        if (last) map.runner = last.runner
        const suggestion = full && challenge(c, map)
        if (suggestion) map.runner = suggestion.runner
        const jobs = attempt === 1 ? paths(map)[0] : route(map, true)
        const [a] = jobs
        Object.assign(map, drawOpponent(prefix + '/' + i + '/' + attempt, c, last?.corp))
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
          if (end.winCondition === 'flatline') break
          turns += end.turns
          const take = end.winner === 'runner' ? site.loot : undefined
          // Divert only if the planned jobs offer no new card and there is
          // no bankable pickup yet. Never choose a completed site again.
          const remaining = jobs.slice(h.stage)
          const divert = remaining.length > 0 && !souvenirs(c, h).length && !(take && need) &&
            remaining.every(s => c.unlocked.includes(s.loot))
          const choices = nextChoices(h)
          const unowned = divert && choices.find(s => !c.unlocked.includes(s.loot))
          const planned = choices.find(s => s.job === remaining[0]?.job)
          h = nextHeist(end.heist, take, undefined, (unowned || planned)?.job)
        }
        const newCard = souvenirs(c, end.heist)[0]
        const saved = bank(c, { ...end, id: prefix + '/map/' + i }, newCard)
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

// Preserve the first two jobs, rewards and skipped upgrade in both arms.
// Take a prefix with a genuine final fork so the alternate job is legal.
function lengths(prefix: string, count: number, start: number) {
  console.log('i,cohort,runner,corp,raids,first,second,third,skipped,reachHQ,win,flat,stolen,loot,turns,hqTurns,actions,hqActions,thirdActions,otherWin')
  for (let i = start; i < start + count; i++) {
    const { h: mix, seed } = plan(prefix, i)
    for (const cohort of ['fresh', 'I', 'IV']) {
      const fresh = cohort === 'fresh'
      const signature = fresh ? 'docklands_pass' : mix.signature
      const tier = cohort === 'IV' ? 4 : 1
      const attempt = fresh ? 1 : mix.attempt
      const map = (count: 2 | 3): Heist => ({
        ...planHeist(signature, tier, attempt, undefined, undefined, false, count),
        ...(fresh && supplyFor(emptyCollection)), runner: fresh ? 'criminal' : mix.runner, corp: mix.corp,
      })
      const long = map(3)
      const options = paths(long)
      const [a, b, extra] = options.find(([x, y, z]) =>
        options.some(([a, b, c]) => a === x && b === y && c !== z))!
      const skipped = finalSites({ ...long, job: b.job }).find(site => site.job !== extra.job)!
      const short = { ...map(2), sites: [a, b, skipped] }
      for (const base of [short, long]) {
        const raids = raidCount(base)
        const jobs = [a, b, extra].slice(0, raids)
        let h: Heist = { ...base, job: a.job, first: a.job }
        let turns = 0, actions = 0, third = 0
        let otherWin: number | undefined
        while (h.job !== 'hq') {
          // Fork after the shared prefix. Swap the two remaining sites,
          // play normally, and keep the counterfactual out of all choices.
          if (h.stage === 3) {
            const alt = play(prepare({ ...h, job: skipped.job }), seed)
            const loot = alt.winner === 'runner' ? skipped.loot : undefined
            const next = nextHeist(alt.heist, loot)
            otherWin = Number(alt.winCondition !== 'flatline' && play(equip(next, true, false), seed).winner === 'runner')
          }
          const end = play(prepare(h), seed)
          turns += end.turns
          actions += end.actions
          if (h.stage === 3) third = end.actions
          if (end.winCondition === 'flatline') break
          h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, jobs[h.stage]?.job)
        }
        const final = h.job === 'hq' ? play(equip(h, true, false), seed) : undefined
        console.log([i, cohort, h.runner, h.corp, raids, a.job, b.job, jobs[2]?.job, skipped.job, Number(!!final),
          Number(final?.winner === 'runner'), !final || final.winCondition === 'flatline' ? h.stage : 0, h.caches, h.loot.length,
          turns + (final?.turns ?? 0), final?.turns ?? 0, actions + (final?.actions ?? 0), final?.actions ?? 0, third, otherWin].join(','))
      }
    }
  }
}

if (process.argv[1]?.endsWith('/campaignBench.ts')) {
  const mode = process.argv[2]
  const [prefix, n, offset] = process.argv.slice(['--careers', '--openings', '--ladder', '--lengths', '--jobs'].includes(mode) ? 3 : 2)
  const count = Number(n), start = Number(offset ?? 0)
  if (!prefix || !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(start) || start < 0)
    throw Error('Usage: node heist/campaignBench.ts [--careers|--openings|--ladder|--lengths|--jobs] prefix count [offset]')
  if (mode === '--lengths') lengths(prefix, count, start)
  else if (mode === '--jobs') jobs(prefix, count, start)
  else if (mode === '--openings') openings(prefix, count, start)
  else if (mode === '--careers') careers(prefix, count, start)
  else run(prefix, count, start, mode === '--ladder')
}
