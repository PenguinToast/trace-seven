import test from 'node:test'
import assert from 'node:assert/strict'
import { cardAbilities } from '../../engine/actions.ts'
import { choose, type Difficulty, type Memory } from '../../ai.ts'
import { fixture, put, rez, add, play, next, run, use } from '../rulings/rigCases.ts'
import type { Match } from '../../engine.ts'
import type { Decision } from '../../engine/api.ts'
import { library } from '../../lists.ts'
import { firstHeist, planHeist } from '../../heist/model.ts'
import { centralCredits, expressCredits, perimeterCredits, type System } from '../../heist/systems.ts'
import { HeistRules } from '../../heist/reference.ts'
import { decisionView, hardPilot } from './pilot.ts'

// Drive real options from the rules engine, including choices that do
// not have a "fully break" shortcut. The policy sees only its own view.
function policy(g: Match, deck: string | Record<string, number>, memory: Memory = {}, level: Difficulty = 'hard') {
  return (d: Decision) => {
    if (d.side === 'corp') return next(d)
    const view = decisionView(g, d)
    // These outcome checks exercise the same decisions after UI copy changes.
    view.prompt = undefined
    for (const a of view.actions) a.label = 'Choose'
    view.decklist = typeof deck === 'string' ? library[deck].cards : deck
    const key = choose(view, level, memory)
    return view.actions.findIndex((o) => o.key === key)
  }
}
function action(g: Match, decide: (d: Decision) => number) {
  const actions = [...g['basics']('runner'), ...cardAbilities(g, 'runner', { phase: 'action' })]
  return actions[decide({ side: 'runner', phase: 'action', options: actions })]
}

function withSystems(g: Match, ...keys: System[]) {
  const h = planHeist('swift', 3, 2)
  const sites = keys.map((system, i) => ({ ...h.sites![i], system, result: 'stolen' as const }))
  Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', sites }) })
}

test('Wake Implant spends three counters to access more cards even when the menu lists the largest spend first', () => {
  const g = fixture()
  withSystems(g)
  add(g, 'sure_gamble')
  const wake = put(g, 'wake_implant_v2a_jrj')
  wake.counters.power = 3
  const breach = run(g, undefined, 'rd')
  breach.flags['breaching:rd'] = 1
  const decide = policy(g, 'spar-criminal')
  play(g.emit('breach'), d => {
    const options = [...d.options].reverse()
    return d.options.indexOf(options[decide({ ...d, options })])
  })
  assert.equal(wake.counters.power, 0)
  assert.equal(breach.extra, 3)
})

test('Stolen access picks the first breach, then Express changes the target even without bot memory', () => {
  for (const central of ['hq', 'rd']) {
    const g = fixture('nbn_reality_plus')
    withSystems(g, 'express', central === 'hq' ? 'switchboard' : 'index')
    add(g, 'hedge_fund')
    add(g, 'hedge_fund')
    for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
    g.runner.credits = 0
    const decide = policy(g, 'spar-criminal')
    const first = action(g, decide)
    assert.equal(first.server, central)
    play(first.exec!(), decide)
    const second = action(g, policy(g, 'spar-criminal'))
    assert.equal(second.server, central === 'hq' ? 'rd' : 'hq')
    play(second.exec!(), decide)
    assert.equal(g.runner.credits, centralCredits + expressCredits)
  }
})

test('Clear the visible three-credit steal fee before chasing agendas in a Paywall finale', () => {
  const g = fixture('nbn_reality_plus')
  withSystems(g)
  const magistrate = rez(g, 'magistrate_revontulet', 'new')
  g.runner.credits = 4
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const decide = policy(g, 'spar-criminal')
  const first = action(g, decide)
  assert.equal(first.server, magistrate.server)
  play(first.exec!(), decide)
  assert(g.corp.discard.includes(magistrate))
})

test('Fund a blocked R&D run or remove the steal fee before starting a Deep Dive sequence', () => {
  for (const tax of [false, true]) {
    const g = fixture('nbn_reality_plus')
    const h = planHeist('jeitinho', 3, 2)
    Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', sites: [] }) })
    if (tax) rez(g, 'magistrate_revontulet', 'new')
    else rez(g, 'maskirovka', 'rd')
    add(g, 'hedge_fund')
    put(g, 'jeitinho')
    add(g, 'deep_dive')
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    g.runner.credits = 4
    const first = action(g, policy(g, 'spar-criminal'))
    if (tax) assert.equal(first.server, 'remote1')
    else assert.equal(first.kind, 'credit')
  }
})

test('Perimeter funds the ice before Express can cover the remaining Bellona steal fee', () => {
  const g = fixture('nbn_reality_plus')
  withSystems(g, 'express')
  put(g, 'cleaver')
  const prize = put(g, 'bellona', 'new')
  prize.faceup = true
  rez(g, 'ablative_barrier', prize.server)
  // One credit for the barrier, five for Bellona.
  g.runner.credits = Math.max(0, 6 - expressCredits - perimeterCredits(1))
  play(g.makeRun('archives'))
  const decide = policy(g, 'spar-criminal')
  assert.notEqual(action(g, decide).server, prize.server)
  withSystems(g, 'express', 'perimeter')
  const strike = action(g, decide)
  assert.equal(strike.server, prize.server)
  play(strike.exec!(), decide)
  assert.ok(g.runner.scored.includes(prize))
})

test('Decline a lethal trash unless Backup draws the cards before Hostile Architecture fires', () => {
  for (const backup of [false, true]) {
    const g = fixture()
    withSystems(g, backup ? 'backup' : 'salvage')
    const danger = rez(g, 'hostile_architecture', 'new')
    play(g.makeRun(danger.server!), policy(g, 'spar-criminal'))
    assert.equal(g.corp.discard.includes(danger), backup)
    assert.equal(g.winner, undefined)
  }
})

test('Nightmare Archive still threatens an Archives breach. Take the point loss when the grip is at risk.', () => {
  for (const state of ['healthy', 'empty', 'injured']) {
    const g = fixture('haas_bioroid_precision_design')
    withSystems(g)
    const nightmare = add(g, 'nightmare_archive', 'discard')
    if (state !== 'empty') add(g, 'sure_gamble')
    if (state === 'injured') g.runner.core = 3
    const before = g.runner.core
    play(g.makeRun('archives'), policy(g, 'spar-criminal'))
    assert.equal(g.runner.core, before + Number(state === 'healthy'))
    assert.equal(g.runner.scored.includes(nightmare), state !== 'healthy')
    assert.equal(g.winner, undefined)
  }
})

test('A Blackout dossier prompts the Runner to keep four cards through the last click', () => {
  const g = fixture('nbn_reality_plus')
  add(g, 'sure_gamble')
  add(g, 'unity')
  add(g, 'unity')
  g.runner.clicks = 1
  g.runner.credits = 5
  const h = { ...planHeist('swift', 3, 2), job: 'hq' as const }
  Object.assign(g, { heist: new HeistRules(h) })
  assert.equal(action(g, policy(g, 'spar-criminal')).id, 'sure_gamble')
  Object.assign(g, { heist: new HeistRules({ ...h, dossier: { plan: 'blackout' } }) })
  assert.equal(action(g, policy(g, 'spar-criminal')).kind, 'draw')
})

test('A full grip can survive an Overwriter hit and still flatline at discard', () => {
  const g = fixture('haas_bioroid_precision_design')
  const h = planHeist('swift', 3, 2)
  Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', dossier: { plan: 'overwrite' } }) })
  const trap = put(g, 'cerebral_overwriter', 'new')
  trap.counters.advancement = 2
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  g.runner.clicks = 1
  g.runner.credits = 0
  assert.equal(action(g, policy(g, 'spar-criminal')).server, trap.server)
  g.runner.core = 4
  assert.notEqual(action(g, policy(g, 'spar-criminal')).server, trap.server)
})

test('N-Pot charges only for the subroutines that currently end the run, with no decoder installed', () => {
  for (const [level, price] of [[0, 3], [2, 6], [4, 9]]) {
    const g = fixture('nbn_reality_plus')
    rez(g, 'n_pot', 'new')
    const server = g.servers.at(-1)!
    const agenda = put(g, 'offworld_office', server.id)
    for (let i = 0; i < level / 2; i++)
      play(g.agenda(put(g, 'offworld_office', 'new'), 'corp'))
    g.runner.credits = 12
    play(g.makeRun(server.id), policy(g, 'spar-criminal'))
    assert.ok(g.runner.scored.includes(agenda))
    assert.equal(g.runner.credits, 12 - price)
  }
})

test('The Lab opening saves the cost of a fracter when the rig already covers R&D', () => {
  const g = fixture('jinteki_restoring_humanity', 'zahya_sadeghi_versatile_smuggler')
  const heist = { ...planHeist('docklands_pass', 1, 1), job: 'lab' as const, stage: 2 as const }
  Object.assign(g, { heist: new HeistRules(heist), turn: 1 })
  put(g, 'carmen')
  put(g, 'sang_kancil')
  put(g, 'n_pot', 'rd')
  for (const id of ['docklands_pass', 'swift', 'tailgate', 'makler']) add(g, id)
  g.corp.credits = 9
  g.runner.credits = 11
  g.runner.clicks = 3
  const decide = policy(g, 'spar-criminal')
  let move = action(g, decide)
  if (move.kind === 'credit') {
    play(move.exec!(), decide)
    move = action(g, decide)
  }
  assert.equal(move.server, 'rd')
  assert.ok(g.runner.credits >= 11)
})

test('Prep funds the opening and fetches the right breaker without seeing the ice', () => {
  for (const job of ['lab', 'warehouse'] as const) {
    const g = fixture('jinteki_restoring_humanity', 'zahya_sadeghi_versatile_smuggler')
    Object.assign(g, { heist: new HeistRules(firstHeist('docklands_pass', 1, 'subsidy', job, 2)) })
    put(g, 'carmen')
    const gate = add(g, 'sang_kancil', 'deck')
    const wall = add(g, 'makler', 'deck')
    add(g, 'docklands_pass')
    const money = add(g, 'sure_gamble')
    const search = add(g, 'mutual_favor')
    put(g, 'n_pot', 'rd')
    put(g, 'palisade', 'hq')
    g.runner.credits = 7
    const decide = policy(g, 'spar-criminal')
    const fund = action(g, decide)
    assert.equal(fund.card, money.uid)
    play(fund.exec!(), decide)
    if (job === 'warehouse') {
      const archives = action(g, decide)
      assert.equal(archives.server, 'archives')
      play(archives.exec!(), decide)
    }
    const tutor = action(g, decide)
    assert.equal(tutor.card, search.uid)
    play(tutor.exec!(), decide)
    if (job === 'warehouse') assert.ok(g.rig.includes(wall))
    else assert.equal(action(g, decide).card, gate.uid)
  }
})

test('Relay intel changes which central to attack first and which breaker to tutor', () => {
  for (const ice of ['barrier', 'sentry'] as const) {
    const g = fixture('nbn_reality_plus', 'zahya_sadeghi_versatile_smuggler')
    const job = new HeistRules(planHeist('docklands_pass', 1, 6, 'relay'), {
      known: ['rd'], guards: { hq: null, rd: null }, profile: { plan: 'paywall', ice },
    })
    Object.assign(g, { heist: job })
    const first = ice === 'barrier' ? 'hq' : 'rd'
    const second = first === 'hq' ? 'rd' : 'hq'
    put(g, 'makler')
    put(g, 'gold_farmer', first)
    put(g, second === 'rd' ? 'n_pot' : 'f2p', second)
    add(g, 'sang_kancil', 'deck')
    add(g, 'carmen', 'deck')
    add(g, 'docklands_pass')
    add(g, 'sure_gamble')
    add(g, 'mutual_favor')
    g.runner.credits = 7
    const decide = policy(g, 'spar-criminal')
    for (const expected of ['sure_gamble', first, 'mutual_favor', second]) {
      const move = action(g, decide)
      assert.equal(move.id ?? move.server, expected)
      play(move.exec!(), decide)
    }
    assert.ok(g.rig.some(p => p.id === (second === 'rd' ? 'sang_kancil' : 'carmen')))
    assert.equal(job.view(g, true).progress, 2)
  }
})

test('The Evidence room counts an early central breach and a paid trash toward different goals', () => {
  const g = fixture('nbn_reality_plus')
  const job = new HeistRules({ ...planHeist('docklands_pass', 1, 2), job: 'evidence' })
  Object.assign(g, { heist: job })
  const agenda = put(g, 'offworld_office', 'new')
  const asset = put(g, 'daily_quest', 'new')
  g.runner.credits = 3
  const decide = policy(g, 'spar-criminal')
  play(g.makeRun(agenda.server!), decide)
  assert.equal(job.view(g, true).progress, 1)
  const scout = action(g, decide)
  assert.ok(scout.server === 'hq' || scout.server === 'rd')
  play(scout.exec!(), decide)
  assert.ok(job.view(g, true).scouted?.includes(scout.server))
  play(g.makeRun(asset.server!), decide)
  assert.ok(g.corp.discard.includes(asset))
  assert.equal(job.view(g, true).progress, 2)
})

test('Lie Low clears a pair of tags or refills the grip. One tag takes a basic removal', () => {
  for (const tags of [0, 1, 2]) {
    const g = fixture('nbn_reality_plus', 'zahya_sadeghi_versatile_smuggler')
    Object.assign(g, { heist: new HeistRules({ ...firstHeist('docklands_pass', 3, 'subsidy', 'warehouse', 2), job: 'hq' }) })
    const event = add(g, 'lie_low')
    g.runner.tags = tags
    g.runner.clicks = 2
    g.runner.credits = 4
    const decide = policy(g, 'spar-criminal')
    const move = action(g, decide)
    if (tags === 1) assert.equal(move.kind, 'remove-tag')
    else assert.equal(move.card, event.uid)
    play(move.exec!(), decide)
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.hand.length, [4, 1, 0][tags])
    assert.equal(g.runner.credits, tags === 1 ? 2 : 3)
  }
})

test('Padma saves a counter on Coalescence and funds the R&D encounter from the next charge', () => {
  const g = fixture('jinteki_restoring_humanity', 'captain_padma_isbister_intrepid_explorer')
  Object.assign(g, { heist: new HeistRules({ ...firstHeist('conduit', 1, 'subsidy', 'lab', 2), job: 'hq' }) })
  const account = put(g, 'coalescence')
  put(g, 'cleaver')
  rez(g, 'palisade', 'rd')
  const agenda = add(g, 'offworld_office', 'deck')
  for (let i = 0; i < 5; i++) add(g, 'cleaver')
  const decide = policy(g, 'spar-shaper')
  const spend = action(g, decide)
  assert.equal(spend.card, account.uid)
  play(spend.exec!(), decide)
  assert.equal(account.counters.power, 1)
  g.runner.credits = 0
  const attack = action(g, decide)
  assert.equal(attack.server, 'rd')
  play(attack.exec!(), decide)
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(account.counters.power, 1)
})

test('Tāo opens R&D for Conduit and keeps that route on the next score', () => {
  const g = fixture(undefined, 'tao_salonga_telepresence_magician')
  const wall = rez(g, 'palisade', 'rd')
  const gate = rez(g, 'whitespace', 'hq')
  put(g, 'unity')
  put(g, 'conduit')
  for (let i = 0; i < 2; i++) {
    play(g.emit('score'), policy(g, 'spar-shaper'))
    assert.equal(gate.server, 'rd')
    assert.equal(wall.server, 'hq')
  }
})

test('Runner funds and pumps Revolver, then spends ammunition instead of trashing it', () => {
  const g = fixture()
  const agenda = put(g, 'offworld_office', 'new')
  agenda.counters.advancement = 2
  rez(g, 'ballista', agenda.server)
  const revolver = put(g, 'revolver')
  g.runner.credits = 2
  for (let n = 0; n < 5; n++) add(g, 'sure_gamble')
  const decide = policy(g, 'nrdb99237')
  const attack = action(g, decide)
  assert.equal(attack.server, agenda.server)
  play(attack.exec!(), decide)
  assert.equal(revolver.counters.power, 5)
  assert.equal(revolver.zone, 'installed')
  assert.ok(g.runner.scored.includes(agenda))
})
test('The Runner exploits an installed Botulus instead of requiring a matching breaker', () => {
  const g = fixture()
  const agenda = put(g, 'offworld_office', 'new')
  agenda.counters.advancement = 2
  rez(g, 'palisade', agenda.server)
  const bot = put(g, 'botulus')
  for (let n = 0; n < 5; n++) add(g, 'sure_gamble')
  const decide = policy(g, 'nrdb92519')
  const attack = action(g, decide)
  assert.equal(attack.server, agenda.server)
  play(attack.exec!(), decide)
  assert.equal(bot.counters.virus, 0)
  assert.ok(g.runner.scored.includes(agenda))
})
test('The Runner accepts a productive tag with Manuel and uses The Twinning for extra accesses', () => {
  const g = fixture()
  put(g, 'manuel_lattes_de_moura')
  const twinning = put(g, 'the_twinning')
  twinning.counters.power = 2
  const event = add(g, 'transfer_of_wealth')
  for (let n = 0; n < 4; n++) add(g, 'hedge_fund')
  for (let n = 0; n < 3; n++) add(g, 'friend_of_a_friend')
  g.runner.credits = 1
  const decide = policy(g, 'nrdb98898')
  const attack = action(g, decide)
  assert.equal(attack.card, event.uid)
  let accesses = 0
  play(attack.exec!(), (d) => {
    if (d.phase === 'access') accesses++
    return decide(d)
  })
  assert.equal(twinning.counters.power, 0)
  assert.equal(g.runner.tags, 1)
  assert.equal(accesses, 4)
})
test('Stargate places a revealed agenda in Archives and the Runner follows it there', () => {
  const g = fixture()
  const stargate = put(g, 'stargate')
  const agenda = add(g, 'offworld_office', 'deck')
  add(g, 'hedge_fund', 'deck')
  for (let n = 0; n < 4; n++) add(g, 'stargate')
  const decide = policy(g, 'snowmelt')
  const start = action(g, decide)
  assert.equal(start.card, stargate.uid)
  play(start.exec!(), decide)
  assert.ok(g.corp.discard.includes(agenda))
  const collect = action(g, decide)
  assert.equal(collect.server, 'archives')
  play(collect.exec!(), decide)
  assert.ok(g.runner.scored.includes(agenda))
})

test('Self-modifying Code searches the stack for the type of ice actually encountered', () => {
  const g = fixture()
  const q = put(g, 'offworld_office', 'new')
  q.counters.advancement = 1
  rez(g, 'palisade', q.server)
  const code = put(g, 'self_modifying_code')
  const gauss = add(g, 'gauss', 'deck')
  add(g, 'azimat', 'deck')
  add(g, 'carmen', 'deck')
  for (let n = 0; n < 5; n++) add(g, 'stargate')
  const decide = policy(g, 'depthsounder')
  play(g.makeRun(q.server!), decide)
  assert.equal(code.zone, 'discard')
  assert.equal(gauss.zone, 'installed')
  assert.ok(g.runner.scored.includes(q))
})

test('Baker stays on a known Archives agenda without spending the stealth credit to redirect', () => {
  const g = fixture()
  const baker = put(g, 'baker')
  const mantle = put(g, 'mantle')
  const agenda = add(g, 'offworld_office', 'discard')
  agenda.faceup = true
  use(g, baker, 'action', policy(g, 'sidechannel'))
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(mantle.counters.credit, 1)
})

test('Mercury redirects through Archives with stealth when the inner servers are locked', () => {
  const g = fixture(undefined, 'mercury_chrome_libertador')
  const baker = put(g, 'baker')
  put(g, 'mantle')
  put(g, 'docklands_pass')
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'rd')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  const agenda = add(g, 'offworld_office')
  const decide = policy(g, 'sidechannel')
  const start = action(g, decide)
  assert.equal(start.card, baker.uid)
  let accesses = 0
  play(start.exec!(), (d) => {
    if (d.phase === 'access') accesses++
    return decide(d)
  })
  assert.equal(accesses, 3)
  assert.ok(g.runner.scored.includes(agenda))
})

test('Mercury spends one Malandragem counter before paying four credits or removing the program', () => {
  const g = fixture('au_co_the_gold_standard_in_clones', 'mercury_chrome_libertador')
  for (let i = 0; i < 2; i++) play(g.agenda(put(g, 'offworld_office', 'new'), 'corp'))
  const agenda = put(g, 'regenesis', 'new')
  rez(g, 'diviner', agenda.server)
  put(g, 'sang_kancil')
  const bypass = put(g, 'malandragem')
  for (let i = 0; i < 4; i++) add(g, 'capybara')
  g.runner.credits = 8
  play(g.makeRun(agenda.server!), policy(g, 'sidechannel'))
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(g.runner.credits, 8)
  assert.equal(bypass.zone, 'installed')
  assert.equal(bypass.counters.power, 1)
})

test('Medium prices the trash fee before running a known asset', () => {
  const g = fixture()
  const asset = rez(g, 'wage_workers', 'new')
  for (let i = 0; i < 4; i++) add(g, 'unity')
  const decide = policy(g, 'spar-shaper', {}, 'medium')
  g.runner.credits = 3
  assert.notEqual(action(g, decide).server, asset.server)
  g.runner.credits = 4
  const breach = action(g, decide)
  assert.equal(breach.server, asset.server)
  play(breach.exec!(), decide)
  assert.ok(g.corp.discard.includes(asset))
})

test('Medium Skirmish budgets a known steal fee after paying for ice', () => {
  const g = fixture()
  const prize = put(g, 'bellona', 'new')
  prize.faceup = true
  rez(g, 'ablative_barrier', prize.server)
  put(g, 'cleaver')
  for (let i = 0; i < 4; i++) add(g, 'unity')
  const decide = policy(g, 'spar-shaper', {}, 'medium')
  g.runner.credits = 5
  assert.notEqual(action(g, decide).server, prize.server)
  g.runner.credits = 6
  const breach = action(g, decide)
  assert.equal(breach.server, prize.server)
  play(breach.exec!(), decide)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
})

test('After Adrian Seis limits access, Mercury can return for the still-hidden agenda', () => {
  const g = fixture('au_co_the_gold_standard_in_clones', 'mercury_chrome_libertador')
  const agenda = put(g, 'regenesis', 'new')
  agenda.counters.advancement = 1
  const server = agenda.server!
  const adrian = rez(g, 'adrian_seis', server)
  rez(g, 'diviner', server)
  put(g, 'sang_kancil')
  for (let i = 0; i < 3; i++) add(g, 'capybara')
  g.runner.clicks = 2
  g.runner.credits = 10
  const memory: Memory = {}
  const decide = policy(g, 'sidechannel', memory)
  const first = action(g, decide)
  assert.equal(first.server, server)
  play(first.exec!(), d => d.side === 'corp' && d.psiBid ? 1 : decide(d))
  assert.equal(adrian.zone, 'discard')
  assert.equal(agenda.zone, 'installed')
  assert.equal(g.runner.credits, 4)

  const retry = (extra: Memory) => action(g, policy(g, 'sidechannel', structuredClone({ ...memory, ...extra })))
  assert.notEqual(retry({ runs: { [server]: 2 } }).server, server)
  assert.notEqual(retry({ checked: [agenda.uid] }).server, server)
  g.runner.credits = 3
  assert.notEqual(retry({}).server, server)
  g.runner.credits = 4
  assert.equal(action(g, policy(g, 'sidechannel', structuredClone(memory), 'medium')).server, server)
  const second = action(g, decide)
  assert.equal(second.server, server)
  play(second.exec!(), decide)
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(g.runner.credits, 0)
})

test('Pinhole Threading only teaches the Runner about the card actually accessed', () => {
  const g = fixture()
  const ignored = put(g, 'urtica_cipher', 'new')
  const agenda = put(g, 'offworld_office', 'new')
  const event = add(g, 'pinhole_threading')
  const m: Memory = {}
  const decide = policy(g, 'sidechannel', m)
  play(g.play(event), (d) => {
    const target = d.options.findIndex((o) => o.label === 'Server 1')
    return target >= 0 ? target : decide(d)
  })
  assert.ok(!m.checked?.includes(ignored.uid))
  assert.ok(!m.agendas?.includes(ignored.uid))
  assert.ok(m.agendas?.includes(agenda.uid))
  assert.deepEqual(m.knownRoots, { [agenda.uid]: 'offworld_office' })
  assert.equal(action(g, decide).server, agenda.server)
})

test('With four credits, reach Sure Gamble before spending on setup, using Telework if available', () => {
  for (const job of [false, true]) {
    const g = fixture()
    if (job) put(g, 'telework_contract')
    const gamble = add(g, 'sure_gamble')
    add(g, 'dzmz_optimizer')
    g.runner.credits = 4
    const decide = policy(g, 'depthsounder')
    const first = action(g, decide)
    if (job) assert.equal(first.id, 'telework_contract')
    else assert.equal(first.kind, 'credit')
    play(first.exec!(), decide)
    assert.equal(action(g, decide).card, gamble.uid)
  }
})

test('Runner refuses lethal optional ice damage but takes a survivable hit to reach an agenda', () => {
  for (const grip of [2, 3]) {
    const g = fixture()
    const agenda = add(g, 'send_a_message', 'deck')
    rez(g, 'semak_samun', 'rd')
    for (let n = 0; n < grip; n++) add(g, 'sure_gamble')
    play(g.makeRun('rd'), policy(g, 'nightshift'))
    assert.ok(!g.winner)
    assert.equal(g.runner.scored.includes(agenda), grip === 3)
  }
})

test('Architect budgets for Semak Samun followed by a possible Fujii steal, even with Audrey charged', () => {
  for (const grip of [4, 5]) {
    const g = fixture('au_co_the_gold_standard_in_clones')
    const agenda = add(g, 'fujii_asset_retrieval', 'deck')
    rez(g, 'semak_samun', 'rd')
    put(g, 'audrey_v2').counters.virus = 2
    for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
    play(g.makeRun('rd'), policy(g, 'nrdb92519'))
    assert.ok(!g.winner)
    assert.equal(g.runner.scored.includes(agenda), grip === 5)
    assert.equal(g.runner.hand.length, grip === 5 ? 0 : grip)
  }
})

test('Architect trashes a charged Phật before using Conduit to steal Fujii', () => {
  const g = fixture('au_co_the_gold_standard_in_clones')
  const agenda = add(g, 'fujii_asset_retrieval', 'deck')
  const asset = rez(g, 'phat_gioan_baotixita', 'new')
  asset.counters.power = 2
  put(g, 'conduit').counters.virus = 3
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const decide = policy(g, 'adv-shaper')
  play(action(g, decide).exec!(), decide)
  assert.ok(g.corp.discard.includes(asset))
  play(action(g, decide).exec!(), decide)
  assert.ok(g.runner.scored.includes(agenda))
  assert.ok(!g.winner)
})

test('Runner budgets for both ice and an advanced Jinteki root, and rechecks after damage', () => {
  const g = fixture('jinteki_restoring_humanity')
  const root = put(g, 'urtica_cipher', 'new')
  root.counters.advancement = 1
  rez(g, 'tithe', root.server)
  for (let n = 0; n < 3; n++) add(g, 'sure_gamble')
  const decide = policy(g, 'nightshift')
  assert.equal(action(g, decide).kind, 'draw')
  // If ice was revealed during a run, do not let the initial plan force a lethal access.
  play(g.makeRun(root.server!), decide)
  assert.equal(g.runner.hand.length, 2)
  assert.ok(!g.winner)
  g.runner.deck.length = 0
  assert.notEqual(action(g, decide).server, root.server)
})

test('With no cards left to draw, the Runner risks a bluff to contest a possible game-winning agenda', () => {
  const g = fixture('jinteki_restoring_humanity')
  const root = put(g, 'sericulture_expansion', 'new')
  root.counters.advancement = 2
  g.runner.deck.length = 0
  add(g, 'sure_gamble')
  g.move(add(g, 'send_a_message'), 'scored')
  g.move(add(g, 'sericulture_expansion'), 'scored')
  g.corp.points = 5
  const decide = policy(g, 'spar-shaper')
  const attack = action(g, decide)
  assert.equal(attack.server, root.server)
  play(attack.exec!(), decide)
  assert.ok(g.runner.scored.includes(root))
})

test('After a successful run at threat four, reserve cards or credits against Measured Response', () => {
  const g = fixture('weyland_consortium_built_to_last')
  for (let n = 0; n < 3; n++) add(g, 'unity')
  put(g, 'docklands_pass')
  add(g, 'hedge_fund')
  g.runner.clicks = 1
  g.runner.credits = 4
  g.runner.points = 4
  const decide = policy(g, 'spar-criminal', { turn: g.turn, success: true })
  assert.equal(action(g, decide).kind, 'draw')
  g.runner.credits = 7
  assert.equal(action(g, decide).kind, 'credit')
  g.runner.points = 3
  assert.equal(action(g, decide).server, 'hq')
})

test('Decline the Manegarm toll on an empty remote if even the upgrade cannot be trashed', () => {
  const g = fixture()
  const gate = rez(g, 'manegarm_skunkworks', 'new')
  g.runner.credits = 0
  g.runner.clicks = 2
  const decide = policy(g, 'spar-criminal')
  play(g.makeRun(gate.server!), decide)
  assert.equal(g.runner.clicks, 2)
  const agenda = put(g, 'project_ingatan', gate.server!)
  play(g.makeRun(gate.server!), decide)
  assert.ok(g.runner.scored.includes(agenda))
})

test('Pay the Manegarm toll when breaching the empty remote secures the cache', () => {
  const g = fixture()
  const gate = rez(g, 'manegarm_skunkworks', 'new')
  const job = new HeistRules(firstHeist('docklands_pass', 3, 'subsidy', 'warehouse', 2))
  Object.assign(g, { heist: job })
  job.breached(g, 'archives')
  job.breached(g, 'hq')
  play(job.offerExit(g), d => d.options.findIndex(a => a.mode === 'push'))
  g.runner.credits = 0
  g.runner.clicks = 2
  play(g.makeRun(gate.server!), policy(g, 'spar-criminal'))
  assert.equal(g.runner.clicks, 0)
})

test('A Runner with two clicks left clears both tags instead of drawing through the last safe window', () => {
  const g = fixture('nbn_reality_plus')
  put(g, 'unity')
  add(g, 'vrcation')
  g.runner.clicks = 2
  g.runner.tags = 2
  g.runner.credits = 4
  const decide = policy(g, 'spar-shaper')
  for (let i = 0; i < 2; i++) {
    const a = action(g, decide)
    assert.equal(a.kind, 'remove-tag')
    play(a.exec!(), decide)
  }
  assert.equal(g.runner.tags, 0)
})

test('Press an open R&D twice with Conduit to reach past a known top card', () => {
  const g = fixture()
  const conduit = put(g, 'conduit')
  const agenda = add(g, 'send_a_message', 'deck')
  add(g, 'hedge_fund', 'deck')
  for (let i = 0; i < 3; i++) add(g, 'rising_tide')
  const decide = policy(g, 'spar-shaper')
  for (let i = 0; i < 2; i++) {
    const a = action(g, decide)
    assert.equal(a.card, conduit.uid)
    play(a.exec!(), decide)
  }
  assert.ok(g.runner.scored.includes(agenda))
})

test('Red Team funds the next attack on open Archives when HQ and R&D are locked', () => {
  const g = fixture(undefined, 'zahya_sadeghi_versatile_smuggler')
  const team = put(g, 'red_team')
  team.counters.credit = 9
  rez(g, 'palisade', 'rd')
  rez(g, 'palisade', 'hq')
  for (let i = 0; i < 3; i++) add(g, 'carmen')
  g.runner.credits = 0
  const decide = policy(g, 'spar-criminal')
  const a = action(g, decide)
  assert.equal(a.card, team.uid)
  play(a.exec!(), decide)
  assert.equal(g.runner.credits, 3)
  assert.equal(team.counters.credit, 6)
})

test('Challenging a server is not a run. Overclock remembers the server it actually attacked', () => {
  const g = fixture()
  put(g, 'climactic_showdown')
  put(g, 'palisade', 'hq')
  put(g, 'whitespace', 'rd')
  const agenda = put(g, 'offworld_office', 'new')
  agenda.counters.advancement = 2
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const memory: Memory = {}
  const decide = policy(g, 'spar-criminal', memory)
  play(g.emit('turnStart'), decide)
  assert.deepEqual(memory.runs, {})
  play(g.play(add(g, 'overclock')), decide)
  assert.deepEqual(memory.runs, { remote1: 1 })
  assert.ok(g.runner.scored.includes(agenda))
})

test('Draw out of lethal range when a checked Clearinghouse cannot be trashed this turn', () => {
  const g = fixture('weyland_consortium_built_to_last')
  const asset = put(g, 'clearinghouse', 'new')
  asset.counters.advancement = 3
  add(g, 'unity')
  add(g, 'carmen')
  add(g, 'hedge_fund')
  g.runner.credits = 0
  const decide = policy(g, 'spar-shaper')
  play(g.makeRun(asset.server!), decide)
  g.runner.clicks = 1
  const save = action(g, decide)
  assert.equal(save.kind, 'draw')
  play(save.exec!(), decide)
  assert.equal(g.runner.hand.length, 3)
})

test('A checked Clearinghouse remains a threat. Fund it and revisit before it fires', () => {
  const g = fixture('weyland_consortium_built_to_last')
  withSystems(g)
  const danger = put(g, 'clearinghouse', 'new')
  danger.counters.advancement = 3
  add(g, 'unity')
  add(g, 'carmen')
  g.runner.credits = 2
  const memory: Memory = {}
  const decide = policy(g, 'spar-shaper', memory)
  play(g.makeRun(danger.server!), decide)
  assert.equal(memory.knownRoots?.[danger.uid], 'clearinghouse')
  const root = g.project('runner').servers.find(s => s.id === danger.server)!.root[0]
  assert.equal(root.id, undefined)
  const fund = action(g, decide)
  assert.equal(fund.kind, 'credit')
  play(fund.exec!(), decide)
  const revisit = action(g, decide)
  assert.equal(revisit.server, danger.server)
  play(revisit.exec!(), decide)
  assert.equal(danger.zone, 'discard')
  // Once the card leaves its server, a replacement in that slot is unknown.
  g.turn++
  action(g, decide)
  assert.equal(memory.knownRoots?.[danger.uid], undefined)
})

test('Only a removed top card warrants repeating a plain R&D breach', () => {
  for (const steal of [false, true]) {
    const g = fixture()
    const top = add(g, steal ? 'offworld_office' : 'hedge_fund', 'deck')
    for (let n = 0; n < 4; n++) add(g, 'unity')
    const memory: Memory = {}
    const decide = policy(g, 'spar-shaper', memory)
    play(g.makeRun('rd'), decide)
    assert.equal(g.runner.scored.includes(top), steal)
    assert.equal(memory.freshRD, steal)
    assert.equal(action(g, decide).server === 'rd', steal)
  }
})

test('Boomerang breaks the two stops on Tocsin and the Runner can still steal', () => {
  const g = fixture()
  const prize = put(g, 'offworld_office', 'new')
  prize.faceup = true
  const ice = rez(g, 'tocsin', prize.server)
  const memory: Memory = {}
  const decide = policy(g, 'spar-criminal', memory)
  const tool = put(g, 'boomerang', undefined, decide)
  assert.equal(memory.marks?.[tool.uid], ice.uid)
  g.runner.credits = 5
  const strike = action(g, decide)
  assert.equal(strike.server, prize.server)
  play(strike.exec!(), decide)
  assert.equal(g.runner.credits, 3)
  assert.ok(g.runner.scored.includes(prize))
})

test('An optional Trick Shot run skips the empty ice lane after taking its prize', () => {
  const g = fixture('nbn_reality_plus')
  withSystems(g)
  const ice = rez(g, 'doomscroll', 'new')
  const event = add(g, 'trick_shot')
  add(g, 'unity')
  g.runner.tags = 1
  const decide = policy(g, 'spar-shaper')
  play(g.play(event), decide)
  assert.equal(g.winner, undefined)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 1)
  assert.equal(ice.zone, 'installed')
})

test('Contest a live income asset when its trash is affordable, and skip the wasted breach when broke', () => {
  const g = fixture()
  const campaign = rez(g, 'nico_campaign', 'new')
  g.corp.credits = 2
  for (let i = 0; i < 4; i++) add(g, 'unity')
  const decide = policy(g, 'spar-criminal')
  g.runner.credits = 1
  assert.notEqual(action(g, decide).server, campaign.server)
  g.runner.credits = 6
  const strike = action(g, decide)
  assert.equal(strike.server, campaign.server)
  play(strike.exec!(), decide)
  assert.ok(g.corp.discard.includes(campaign))
})

test('Hard finishes the three centrals before using Deep Dive to steal from the set-aside cards', () => {
  const g = fixture()
  add(g, 'hedge_fund')
  const prize = add(g, 'offworld_office', 'deck')
  add(g, 'hedge_fund', 'deck')
  add(g, 'deep_dive')
  add(g, 'deep_dive')
  add(g, 'deep_dive')
  g.runner.credits = 2
  const decide = policy(g, { deep_dive: 3 })
  for (let i = 0; i < 3; i++) {
    const attempt = action(g, decide)
    assert.equal(attempt.kind, 'run')
    if (i === 2) assert.equal(attempt.server, 'archives')
    play(attempt.exec!(), decide)
    assert.equal(g.project('runner').centralRuns?.length, i + 1)
  }
  assert.deepEqual(g.project('runner').centralRuns, ['hq', 'rd', 'archives'])
  assert.equal(g.project('corp').centralRuns, undefined)
  const payoff = action(g, decide)
  assert.equal(payoff.id, 'deep_dive')
  play(payoff.exec!(), decide)
  assert.ok(g.runner.scored.includes(prize))
})

test('A known blocker on another central keeps Hard from probing empty Archives for a combo', () => {
  for (const id of ['deep_dive', 'chain_reaction']) {
    const g = fixture()
    rez(g, 'maskirovka', 'rd')
    rez(g, 'maskirovka', 'hq')
    add(g, 'hedge_fund')
    add(g, id)
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    g.runner.credits = 4
    assert.equal(action(g, policy(g, { [id]: 1, sure_gamble: 2 })).kind, 'credit')
  }
})

test('On a last-click run a click-loss row can fire, saving the credit needed to steal', () => {
  const g = fixture()
  const prize = put(g, 'napd_contract', 'new')
  prize.faceup = true
  rez(g, 'enigma', prize.server!)
  put(g, 'gordian_blade')
  g.runner.clicks = 1
  g.runner.credits = 5
  g.runner.extraPoints = g.goal - 2
  g.check()
  const pilot = hardPilot(g, 'runner', { enigma: 1, napd_contract: 1 })
  const options = g['clickActions']('runner')
  const chosen = options[pilot({ side: 'runner', phase: 'action', options })]
  assert.equal(chosen.server, prize.server)
  assert.throws(() => play(chosen.exec!(), pilot), () => g.winner === 'runner')
  assert.equal(g.runner.credits, 0)
})
