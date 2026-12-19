import { eventNumber } from '../../engine/eventWindow.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { Decision, Flow } from '../../engine/api.ts'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { library } from '../../lists.ts'
import type { MissionId } from '../../types.ts'
import { add, agenda, exercise, install, pass, pick, standIn, start, step } from '../rulings/corpRulingsHelpers.ts'

// A neutral deal keeps random agenda accesses, identity triggers and
// chapter-specific opening cards out of the timing tests.
function scenario(id: MissionId) {
  const corp = { ...decks['starter-corp'], cards: { hedge_fund: 40 }, format: 'open' }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 }, format: 'open' }
  const g = new Match('mission', corp, runner, id)
  start(g)
  g.corp.credits = g.runner.credits = 30
  return g
}
function endTurn(g: Match) {
  const serial = g.serial
  for (let n = 0; n < 50; n++) {
    if (g.winner || serial !== g.serial) return
    const v = g.project(g.project('corp').decision)
    const action = ['end-turn', 'credit', 'continue']
      .map((k) => v.actions.find((a) => a.kind === k))
      .find(Boolean)
    g.apply(v.side, (action ?? v.actions[0]).key)
  }
  assert.fail('Turn did not end')
}
const mission = (g: Match) => g.project('corp').mission!
function effect(g: Match, flow: Flow, choose: (d: Decision) => number = pass) {
  assert.ok(!g.winner)
  try {
    exercise(flow, choose)
  } catch (err) {
    // The engine uses a nonlocal exit to stop nested effects on a win.
    if (typeof err !== 'symbol' || !g.winner) throw err
  }
}
const breach = (g: Match, id: string) => effect(g, g.breach(id))
const score = (g: Match, server = 'new') => effect(g, g.score(agenda(g, 'offworld_office', server)))

test('Receipt needs HQ before Archives, ignores a jack out, and resolves every access before victory', () => {
  const g = scenario('receipt')
  endTurn(g)
  breach(g, 'archives')
  effect(g, g.makeRun('hq'), (d) => pick(d, 'Jack out'))
  assert.deepEqual(mission(g).progress, [0])
  breach(g, 'hq')
  assert.deepEqual(mission(g).targets, ['archives'])
  add(g, 'offworld_office', 'discard')
  add(g, 'offworld_office', 'discard')
  const run = g.project('runner').actions.find((a) => a.kind === 'run' && a.server === 'archives')!
  g.apply('runner', run.key)
  let accesses = 0
  for (let i = 0; i < 20 && !g.winner; i++) {
    const v = g.project(g.project('corp').decision)
    assert.deepEqual(v.mission!.progress, [1])
    if (v.phase === 'access') accesses++
    g.apply(v.side, (v.actions.find((a) => a.kind === 'continue') ?? v.actions[0]).key)
  }
  assert.equal(accesses, 2)
  assert.equal(g.runner.points, 4)
  assert.equal(g.project('runner').agendaWin, undefined)
  assert.deepEqual(mission(g).progress, [2])
  assert.equal(g.winner, 'runner')
  assert.equal(g.reason, 'Mission complete')
})

test('Terms counts R&D once per round and clears the round indicator at the next Corp turn', () => {
  const g = scenario('terms')
  for (let round = 1; round <= 3; round++) {
    assert.deepEqual(mission(g).progress, [round - 1, 0])
    endTurn(g)
    breach(g, 'rd')
    if (round < 3) breach(g, 'rd')
    assert.deepEqual(mission(g).progress, [round, 1])
    endTurn(g)
  }
  assert.equal(g.winner, 'runner')
})

test('License requires the points and no tags at the end of a Runner turn with an HQ breach', () => {
  const g = scenario('license')
  endTurn(g)
  add(g, 'offworld_office', 'deck')
  breach(g, 'rd')
  breach(g, 'hq')
  exercise(g.tag(1))
  assert.deepEqual(mission(g).progress, [2, 1, 1])
  endTurn(g)
  endTurn(g)
  exercise(g.removeTags(1))
  assert.deepEqual(mission(g).progress, [2, 0, 0])
  endTurn(g)
  endTurn(g)
  breach(g, 'hq')
  assert.equal(g.winner, undefined)
  endTurn(g)
  assert.equal(g.winner, 'runner')
})

test('Line checks for ice at score time, including unrezzed ice, and completes the score effect', () => {
  const g = scenario('line')
  score(g)
  assert.deepEqual(mission(g).progress, [0])
  const ice = install(g, 'palisade', 'new')
  assert.equal(ice.rezzed, false)
  const before = g.corp.credits
  score(g, ice.server)
  assert.equal(g.corp.credits, before + 7)
  assert.deepEqual(mission(g).progress, [1])
  assert.equal(g.winner, 'corp')
})

for (const id of ['vault', 'clinic', 'seal'] as const) {
  test(id + ' fails on the third finished breach of its protected server', () => {
    const g = scenario(id)
    const target = { vault: 'hq', clinic: 'rd', seal: 'archives' }[id]
    endTurn(g)
    breach(g, target === 'hq' ? 'rd' : 'hq')
    breach(g, target)
    breach(g, target)
    assert.deepEqual(mission(g).progress, [0, 2])
    breach(g, target)
    assert.deepEqual(mission(g).progress, [0, 3])
    assert.equal(g.winner, 'runner')
    assert.match(g.reason!, /breached 3 times/)
  })
}
test('Vault defense lasts six full Runner turns', () => {
  const g = scenario('vault')
  for (let i = 0; i < 6; i++) {
    endTurn(g)
    assert.deepEqual(mission(g).progress, [i, 0])
    assert.equal(g.winner, undefined)
    endTurn(g)
  }
  assert.equal(g.winner, 'corp')
  assert.deepEqual(mission(g).progress, [6, 0])
})

test('Photo uses Archives size on entry even if stealing from it leaves fewer than seven cards', () => {
  const g = scenario('photo')
  while (g.corp.discard.length < 6) add(g, 'hedge_fund', 'discard')
  breach(g, 'archives')
  assert.equal(g.winner, undefined)
  add(g, 'offworld_office', 'discard')
  breach(g, 'archives')
  assert.equal(g.corp.discard.length, 6)
  assert.deepEqual(mission(g).progress, [7])
  assert.equal(g.winner, 'runner')
})

test('Fraud counts landed tags across removals and requires a score in either order', (t) => {
  const g = scenario('fraud')
  standIn(t, g.runner.identity, {
    on: {
      beforeTag: function* (game) {
        game.flags.incomingTags--
      },
    },
  })
  exercise(g.tag(3))
  exercise(g.removeTags(2))
  score(g)
  assert.deepEqual(mission(g).progress, [2, 1])
  effect(g, g.tag(2))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.winner, 'corp')
  const other = scenario('fraud')
  exercise(other.tag(4))
  assert.deepEqual(mission(other).progress, [3, 0])
  score(other)
  assert.equal(other.winner, 'corp')
})

test('Envelopes counts distinct root collections, including cross-server Pinhole Threading', () => {
  const g = scenario('envelopes')
  const ice = install(g, 'palisade', 'new')
  const first = install(g, 'nico_campaign', ice.server)
  endTurn(g)
  breach(g, first.server!)
  assert.deepEqual(mission(g).progress, [0])
  const pinhole = add(g, 'pinhole_threading')
  effect(g, g.play(pinhole), (d) => (d.phase === 'access' ? pick(d, /^Trash/) : pass(d)))
  assert.equal(first.zone, 'discard')
  assert.deepEqual(mission(g).progress, [1])
  install(g, 'offworld_office', ice.server)
  breach(g, ice.server!)
  assert.deepEqual(mission(g).progress, [1])
  const second = install(g, 'offworld_office', 'new')
  breach(g, second.server!)
  const third = install(g, 'nico_campaign', 'new')
  assert.deepEqual(mission(g).targets, [third.server])
  effect(g, g.breach(third.server!), (d) => pick(d, /^Trash/))
  assert.equal(g.winner, 'runner')
  assert.deepEqual(mission(g).progress, [3])
})

test('Ballots counts different remote servers rather than agendas', () => {
  const g = scenario('ballots')
  const ice = install(g, 'palisade', 'new')
  score(g, ice.server)
  score(g, ice.server)
  assert.deepEqual(mission(g).progress, [1])
  assert.ok(!mission(g).targets.includes(ice.server!))
  score(g)
  assert.equal(g.winner, 'corp')
  assert.equal(g.reason, 'Mission complete')
})

test('Renew requires all three centrals plus points and seal requires four points', () => {
  const g = scenario('renew')
  breach(g, 'rd')
  breach(g, 'archives')
  breach(g, 'hq')
  assert.deepEqual(mission(g).progress, [1, 1, 1, 0])
  add(g, 'send_a_message', 'deck')
  breach(g, 'rd')
  assert.equal(g.winner, 'runner')
  const seal = scenario('seal')
  score(seal)
  assert.deepEqual(mission(seal).progress, [2, 0])
  score(seal)
  assert.equal(seal.winner, 'corp')
})

for (const id of ['renew', 'seal'] as const) {
  test(id + ' deadline applies only when the final playable turn ends', () => {
    const g = scenario(id)
    const deadline = id === 'renew' ? 20 : 15
    for (let i = 0; i < deadline; i++) {
      assert.equal(g.winner, undefined)
      endTurn(g)
    }
    assert.equal(g.winner, id === 'renew' ? 'corp' : 'runner')
    assert.match(g.reason!, /Six o’clock/)
  })
}

test('Normal Netrunner victory takes priority over a mission that would complete on the same breach', () => {
  const g = scenario('receipt')
  breach(g, 'hq')
  g.runner.extraPoints = 5
  add(g, 'offworld_office', 'discard')
  breach(g, 'archives')
  assert.equal(g.reason, 'Agenda points')
  const decisiveSteal = { source: 'offworld_office', from: 'archives', previous: 5 }
  for (const side of ['runner', 'corp'] as const) {
    const view = g.project(side)
    const steal = view.events!.findLast(e => e.kind === 'steal')!
    const event = eventNumber(view, steal)
    assert.deepEqual(view.agendaWin, { ...decisiveSteal, at: steal.at, event })
    assert.deepEqual(view.resultCause, { kind: 'event', event })
  }
  const ordinary = new Match('outside', decks['starter-corp'], decks['starter-runner'])
  assert.equal('mission' in ordinary.project('runner'), false)
})

test('Chapter opening positions are reproducible and never disclose hidden roots or mutate past frames', () => {
  const open = () => new Match('envelopes', library.undertow, decks.conduit, 'envelopes')
  const g = open()
  const f = g.frame()
  assert.deepEqual(f, open().frame())
  assert.deepEqual(f.runner.mission, f.corp.mission)
  assert.equal(f.runner.mission!.targets.length, 3)
  for (const s of f.runner.servers) assert.ok([...s.root, ...s.ice].every((p) => !p.id))
  const cards = [...g.corp.hand, ...g.corp.deck, ...g.corp.discard, ...g.installed('corp')]
  const counts: Record<string, number> = {}
  for (const p of cards) counts[p.id] = (counts[p.id] ?? 0) + 1
  assert.deepEqual(counts, library.undertow.cards)
  step(g, 'mulligan')
  step(g, 'keep')
  const fourth = install(g, 'nico_campaign', 'new')
  assert.equal(fourth.server, 'remote4')
  assert.equal(mission(g).targets.length, 4)
  assert.equal(f.runner.mission!.targets.length, 3)
})
