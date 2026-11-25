import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { fixture, put, rez, add, play, next } from '../rulings/rigCases.ts'
import type { Match } from '../../engine.ts'
import type { Decision } from '../../engine/api.ts'
import { library } from '../../lists.ts'

// Drive real options from the rules engine, including choices that do
// not have a "fully break" shortcut. The policy sees only its own view.
function policy(g: Match, deck: string, memory: Memory = {}) {
  return (d: Decision) => {
    if (d.side === 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const view = g.project('runner')
    g['current'] = previous
    view.decklist = library[deck].cards
    const key = choose(view, 'hard', memory)
    return view.actions.findIndex((o) => o.key === key)
  }
}
function action(g: Match, decide: (d: Decision) => number) {
  const actions = [...g['basics']('runner'), ...g['paid']('runner', 'action', false, false)]
  return actions[decide({ side: 'runner', phase: 'action', options: actions })]
}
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
