/** Paired self-play using each seat's projected information. */
import { createHash } from 'node:crypto'
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { profile } from './corp.ts'
import { equipmentFor, pinSpare, presets, runnerFor, validGear, validSideboard } from './kits.ts'
import { factions } from './roster.ts'
import { heistLevel, nextHeist, planHeist, raid, runnerIds, signatures, validSecurity, type Heist, type RaidCount, type Security } from './model.ts'
import { corps, type CorpKey } from './plans.ts'
import { heistDeal, report } from './setup.ts'

export function plan(prefix: string, i: number, level: Security = 3, raids: RaidCount = 3) {
  const seed = prefix + '/' + i
  const roll = createHash('sha256').update('planner/' + seed).digest()
  const roster = raids === 2 ? factions : runnerIds
  const runner = roster[Math.floor(i / 4) % roster.length]
  const corp = (Object.keys(corps) as CorpKey[])[i % 4]
  const h = { ...planHeist(signatures[roll[0] % signatures.length], level, 2 + roll.readUInt32BE(1), undefined, undefined, false, raids), runner, corp }
  return { h, seed, roll }
}

export function play(h: Heist, seed: string, opening?: 'target' | 'job', pilot = 2,
  auditOpening?: 'rd' | 'remote1', recruitJournalist = false) {
  if (h.job === 'hq' && h.gear) {
    const gear = h.gear
    if (!validGear(gear, h)) throw Error('Illegal gear ' + gear)
    h = { ...h, gear: equipmentFor(h).filter(id => gear.includes(id)) }
  }
  if (h.sideboard && !validSideboard(h.sideboard, h)) throw Error('Illegal sideboard ' + h.sideboard)
  const { corp, runner, setup } = heistDeal(h, seed)
  const g = new Match(seed + '/' + h.job, corp, runner, { heist: h, setup })
  const memories: { corp: Memory; runner: Memory } = { corp: {}, runner: {} }
  const firstCard = g.runner.hand[0]
  let firstInstalled = false
  let firstRun = ''
  let moves = 0, actions = 0, runnerTurns = 0, forkable = false, targetFirst = false
  while (!g.winner) {
    if (++moves > 4000) throw Error('Possible stall on ' + seed + ' ' + JSON.stringify(h))
    const side = g.actingSeat, v = g.project(side)
    if (!firstRun && v.run) firstRun = v.run.server
    if (side === 'runner' && v.phase === 'action' && v.active === 'runner') {
      actions++
      runnerTurns = g.turn
    }
    // Mask alternate first targets only for the matched Audit opening trials.
    // After the first run begins the same pilot sees every available target.
    if (!firstRun && auditOpening && side === 'runner' && v.heist?.project &&
        v.heist.targets.includes(auditOpening)) v.heist.targets = [auditOpening]
    let key = choose(v, side === 'runner' ? pilot : heistLevel(h), memories[side])
    // A career pursuing the Journalist can commit to publishing a stolen
    // project. This changes only the actual cash/publicity choice, never
    // the steal or the preceding raids.
    if (recruitJournalist && side === 'runner') key = v.actions.find(a => a.mode === 'publish')?.key ?? key
    // Change only the first ordinary run, leaving the initial economy,
    // encounters, later runs and all Corp decisions to the shared pilots.
    // Nothing here inspects a facedown root, hidden ice or the Corp hand.
    if (side === 'runner' && !firstRun && !forkable && v.heist) {
      const selected = v.actions.find(a => a.key === key)
      const { systemTarget, project, targets } = v.heist
      const lane = systemTarget?.status === 'installed' ? systemTarget.lane
        : project === 'remote1' || project === 'archives' ? project : undefined
      if (lane && selected?.kind === 'run') {
        const target = v.actions.find(a => a.kind === 'run' && a.server === lane)
        const job = selected.server !== lane && targets.includes(selected.server!) ? selected
          : v.actions.find(a => a.kind === 'run' && a.server !== lane && targets.includes(a.server!))
        if (target && job) {
          forkable = true
          key = opening === 'target' ? target.key : opening === 'job' ? job.key : key
          targetFirst = key === target.key
        }
      }
    }
    g.apply(side, key)
    // Observe the original physical draw, even after the mulligan. This
    // outcome is logged only after applying the chosen move.
    if (firstCard?.zone === 'installed') firstInstalled = true
  }
  const end = g.project('runner').heist!
  const learned = end.scouted?.length ? report(h, seed, end.scouted) : {}
  const scored = end.systemTarget?.status === 'scored' || (end.boardCards && end.project === 'scored')
  const heist = { ...h, ...learned, bonus: end.bonus,
    ...(scored && { systemScored: true }), ...(end.payload && { payload: end.payload }),
    intel: [...new Set([...h.intel, ...end.intel])] }
  return { winner: g.winner, winCondition: g.winCondition, reason: g.reason, heist, turns: g.turn,
    runnerTurns, runnerPoints: g.runner.points, actions, forkable, targetFirst, firstRun, firstInstalled }
}

// The three historical experiments below use the two-raid layout.
// Force all nine combinations on the same two sites. Independent of prep
// difficulty and always with both reports, so we isolate the value of theft.
export function outcomes(prefix: string, count: number, start = 0, level: Security = 3) {
  console.log('seed,runner,corp,plan,ice,sig,system1,system2,defense,result1,result2,win,flat,turn')
  for (let i = start; i < count + start; i++) {
    const { h, seed, roll } = plan(prefix, i, level, 2)
    const { plan: enemyPlan, ice } = profile(seed, h.corp)
    const kit = runnerFor(h), tools = kit.tools
    const breaker = kit.breakers[['barrier', 'code gate', 'sentry'].indexOf(ice)]
    const gear = [breaker, tools[roll[6] % tools.length]]
    const outcomes = ['lost', 'off', 'stolen'] as const
    for (const one of outcomes) for (const two of outcomes) {
      let board: Heist = h
      for (const result of [one, two])
        board = nextHeist({ ...board, bonus: result === 'stolen' }, result === 'lost' ? undefined : raid(board)!.loot)
      const boards = Object.values(presets(board))
      board = { ...board, ...report(board, seed, ['hq', 'rd']), gear, sideboard: boards[roll[7] % boards.length] }
      const end = play(board, seed)
      console.log([seed, h.runner, h.corp, enemyPlan, ice, h.signature, ...board.sites!.map(s => s.system),
        one, two, Number(end.winner === 'runner'), Number(end.winCondition === 'flatline'), end.turns].join(','))
    }
  }
}

// Make between-job choices using earned reports only.
export function fit(h: Heist): Heist {
  const { ice, plan } = h.dossier ?? {}
  const deals = presets(h), kit = runnerFor(h)
  if (h.job === 'relay') {
    // The first raid's loan is picked before the Corp is revealed.
    const loan = ice ? (ice === 'code gate' ? 2 : 0) : Number(h.stage > 1 && (h.corp === 'weyland' || h.corp === 'hb'))
    if ((h.edition ?? 0) >= 14)
      return { ...h, sideboard: pinSpare({ ...h, sideboard: deals.pressure }, kit.breakers[loan]) }
    return { ...h, sideboard: deals.pressure, gear: [kit.breakers[loan]] }
  }
  if (h.job !== 'hq') return { ...h, sideboard: deals.signature }
  const breaker = kit.breakers[ice ? ['barrier', 'code gate', 'sentry'].indexOf(ice) : 0]
  const denial = plan === 'assets' || plan === 'skunkworks' || plan === 'paywall'
  const board = denial ? deals.denial : plan === 'damage' || plan === 'demolition' ? deals.protection : deals.pressure
  return { ...h, gear: [breaker, denial ? 'cacophony' : 'k2cp_turbine'], sideboard: board }
}

// Pair job-first and target-first openings across all six site orders.
// If the pilot starts with a run event or has no alternative, both arms coincide.
export function routes(prefix: string, count: number, start = 0, level: Security = 3) {
  console.log('seed,runner,corp,sig,job1,job2,job3,sys1,sys2,threat,id1,id2,id3,targetFirst1,targetFirst2,firstRun1,firstRun2,' +
    'result1,result2,plan1,ice1,plan2,ice2,flat,turns1,turns2,turns3,win')
  for (let i = start; i < count + start; i++) {
    const { h, seed } = plan(prefix, i, level, 2)
    const fork = (before: Heist) => {
      const paid = fit(before)
      const job = play(paid, seed, 'job')
      return [job, job.forkable ? play(paid, seed, 'target') : job]
    }
    const advance = (end: ReturnType<typeof play>, job?: Heist['first']) =>
      nextHeist(end.heist, end.winner === 'runner' ? raid(end.heist)!.loot : undefined, undefined, job)
    const result = (end?: ReturnType<typeof play>) =>
      !end || end.winner !== 'runner' ? 'lost' : end.heist.bonus ? 'stolen' : end.heist.systemScored ? 'scored' : 'off'
    const scores = new Map<string, ReturnType<typeof play>>()
    for (const a of h.sites!) {
      const first = fork({ ...h, first: a.job, job: a.job })
      for (const b of h.sites!) {
        if (a === b) continue
        const c = h.sites!.find(s => s !== a && s !== b)!
        for (const [u, one] of first.entries()) {
          const dead = one.winCondition === 'flatline'
          const second = dead ? [undefined, undefined] : fork(advance(one, b.job))
          for (const [w, two] of second.entries()) {
            let hq: ReturnType<typeof play> | undefined
            if (two && two.winCondition !== 'flatline') {
              const board = fit(advance(two))
              const key = JSON.stringify([board.loot, board.sites, board.dossier, board.sideboard, board.gear])
              hq = scores.get(key) ?? play(board, seed)
              scores.set(key, hq)
            }
            console.log([i, h.runner, h.corp, h.signature, a.job, b.job, c.job, a.system, b.system, c.system,
              a.loot, b.loot, c.loot, u, w, one.firstRun, two?.firstRun, result(one), result(two),
              one.heist.dossier?.plan, one.heist.dossier?.ice, two?.heist.dossier?.plan, two?.heist.dossier?.ice,
              dead ? 1 : !hq ? 2 : hq.winCondition === 'flatline' ? 3 : 0, one.turns, two?.turns, hq?.turns,
              Number(hq?.winner === 'runner')].join(','))
          }
        }
      }
    }
  }
}

// Same two pickups, thefts, enemy, reports and seed in all 45 arms.
// Relative breaker slots let a fixed strategy cover the reported ice.
function builds(prefix: string, count: number, start: number, level: Security) {
  console.log('seed,runner,corp,plan,ice,signature,loot1,loot2,perk1,perk2,threat,build,gear,win,flat,turn')
  for (let i = start; i < count + start; i++) {
    const { h, seed, roll } = plan(prefix, i, level, 2)
    let finale: Heist = h
    for (const byte of [roll[9], roll[10]]) {
      const reward = raid(finale)!.loot
      finale = nextHeist({ ...finale, bonus: byte < 154 }, reward)
    }
    finale = fit({ ...finale, ...report(finale, seed, ['hq', 'rd']) })
    const { plan: style, ice } = finale.dossier!
    const [one, two, unvisited] = finale.sites!
    const kit = runnerFor(finale)
    const breaker = finale.gear![0]
    const gear = [...kit.tools, ...kit.breakers.filter(id => id !== breaker)]
    const options = {
      ...presets(finale),
      one: presets({ ...finale, signature: one.loot }).signature,
      two: presets({ ...finale, signature: two.loot }).signature,
      all: ['gourmand', 'airbladex_jsrf_ed', 'steelskin_scarring', 'creative_commission', 'overclock', 'overclock'],
      armor: ['airbladex_jsrf_ed', 'gourmand', 'gourmand', 'steelskin_scarring', 'overclock', 'overclock'],
    }
    const tag = [i, h.runner, h.corp, style, ice, h.signature, one.loot, two.loot,
      one.result === 'stolen' ? one.system : '', two.result === 'stolen' ? two.system : '', unvisited.system]
    for (const [name, sideboard] of Object.entries(options)) {
      if (!validSideboard(sideboard, finale)) throw Error('Invalid build ' + name)
      for (const [slot, other] of gear.entries()) {
        const end = play({ ...finale, sideboard, gear: [breaker, other] }, seed)
        console.log([...tag, name, slot, Number(end.winner === 'runner'),
          Number(end.winCondition === 'flatline'), end.turns].join(','))
      }
    }
  }
}

if (process.argv[1]?.endsWith('/raidBench.ts')) {
  const [mode, prefix, n, offset] = process.argv.slice(2)
  const count = Number(n), start = Number(offset ?? 0), level = Number(process.env.SECURITY ?? 3)
  if (!validSecurity(level) || !['outcomes', 'routes', 'builds'].includes(mode) ||
    !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(start) || start < 0)
    throw Error('Usage: SECURITY=3 node heist/raidBench.ts outcomes|routes|builds prefix count [offset]')
  if (mode === 'builds') builds(prefix, count, start, level)
  else if (mode === 'routes') routes(prefix, count, start, level)
  else outcomes(prefix, count, start, level)
}
