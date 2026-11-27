import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { Match } from '../../engine.ts'
import { cards, decks } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import { sabotage } from '../../engine/cards/shared/events.ts'
import type { Piece, Flow, Decision } from '../../engine/api.ts'

const fixture = () => {
  const g = new Match('expanded', decks['starter-corp'], decks['starter-runner'])
  g.serial = 2
  g.active = 'runner'
  g.runner.credits = g.corp.credits = 20
  g.runner.clicks = g.corp.clicks = 3
  return g
}
let uid = 0
function create(g: Match, id: string, zone: 'deck' | 'hand' = 'hand') {
  const card = cards[id]
  const p: Piece = {
    card,
    id,
    owner: card.side,
    uid: 'fixture' + uid++,
    installed: -1,
    zone,
    counters: {},
    marks: {},
    rezzed: false,
    faceup: false,
  }
  g[p.owner][zone].unshift(p)
  return p
}
function advance<T>(flow: Flow<T>, pick?: (d: Decision) => number | undefined) {
  let step = flow.next()
  for (let n = 0; !step.done; n++) {
    assert.ok(n < 100, 'Decision loop')
    const d = step.value
    const i =
      pick?.(d) ??
      Math.max(
        0,
        d.options.findIndex((o) => o.kind === 'continue' || o.label === 'Decline'),
      )
    assert.ok(d.options[i], d.prompt || d.phase)
    step = flow.next(i)
  }
  return step.value
}
function installed(g: Match, id: string, site?: string) {
  const p = create(g, id)
  advance(g.install(p, site, Infinity))
  if (p.owner === 'corp' && p.card.type !== 'agenda') advance(g.rez(p, Infinity))
  return p
}

test('Every catalog definition and alternate face resolves to local art. All events, operations, resources and upgrades have behavior.', () => {
  const all = Object.values(cards)
  assert.equal(all.length, 613)
  assert.equal(all.filter((c) => c.designer === 'null_signal_games').length, 606)
  for (const card of all) {
    for (const f of [card, ...card.faces]) {
      assert.match(f.art, /^\/art\/objects\//)
      assert.ok(existsSync(new URL('../../../library' + f.art, import.meta.url)), card.id)
    }
    if (['operation', 'event', 'resource', 'upgrade'].includes(card.type)) {
      const def = registry[card.id]
      assert.ok(def && Object.keys(def).length, card.id)
    }
  }
})
test('NRDB 1135 1138 · IP Enforcement takes the agenda from the Runner, loses old counters, charges X and checks remaining tags', () => {
  const g = fixture(),
    a = create(g, 'offworld_office')
  g.move(a, 'scored', 'runner')
  g['check']()
  assert.equal(g.runner.points,2)
  a.counters.agenda = 3
  g.runner.tags = 3
  const op = create(g, 'ip_enforcement')
  advance(g.play(op), (d) => (d.prompt?.startsWith('Pay X') ? 2 : undefined))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.scored.length, 0)
  g['check']()
  assert.equal(g.runner.points,0)
  assert.equal(a.zone, 'installed')
  assert.equal(a.counters.agenda, undefined)
  assert.equal(a.counters.advancement, 1)
  assert.equal(g.corp.credits, 18)
})
test('NRDB 1142 · Maintenance Access passes Archives and faces HQ approach effects', () => {
  for (const target of ['archives', 'hq']) {
    const g = fixture()
    installed(g, 'manegarm_skunkworks', target)
    const op = create(g, 'maintenance_access')
    g.runner.credits = 0
    g.runner.clicks = 1
    advance(g.play(op))
    assert.equal(!!g.flags['success:hq'], target === 'archives')
    assert.equal(g.flags['success:archives'], undefined)
  }
})
test('NRDB 1207 1208 1209 · Sabotage cannot elect a shortage when the other pile still has cards', () => {
  for (const [hand, deck] of [
    [1, 4],
    [4, 1],
    [0, 1],
  ]) {
    const g = fixture()
    g.corp.deck.splice(deck)
    g.corp.hand.splice(hand)
    advance(sabotage(g, 3), (d) => d.options.length - 1)
    assert.equal(g.corp.discard.length, Math.min(3, deck + hand))
    assert.ok(g.corp.discard.every((q) => !q.faceup))
    assert.ok(!g.flags.runnerTrash)
  }
})
test('NRDB 1371 1372 1373 1374 · Flagship limits additional accesses after payment or trash but stops on capture', () => {
  for (const capture of [false, true]) {
    const g = fixture()
    const flag = installed(g, 'flagship', 'rd')
    installed(g, 'perfect_recall', 'rd')
    if (capture) installed(g, 'cupellation')
    const twinning = installed(g, 'the_twinning')
    twinning.counters.power = 2
    for (let i = 0; i < 3; i++) create(g, 'hedge_fund', 'deck')
    let count = 0
    advance(g.makeRun('rd'), (d) => {
      if (d.prompt?.startsWith('Spend power')) return 2
      if (d.phase === 'access') {
        count++
        if (d.focus === flag)
          return d.options.findIndex((o) => o.label.startsWith(capture ? 'Host' : 'Trash'))
      }
    })
    assert.equal(count, capture ? 5 : 2)
    const totals = g.project('runner').events!.flatMap(e =>
      e.kind === 'run' && e.access ? [e.access.total] : [])
    assert.deepEqual(totals, capture ? [undefined, 5, 5, 5, 5] : [undefined, undefined])
    assert.equal(twinning.counters.power, 0)
    assert.equal(g.flags['success:rd'], undefined)
    assert.equal(g.flags['breach:rd'], 1)
  }
})
test('NRDB 1379 · Shackleton checks the source of a payment before it is trashed', () => {
  for (const temporary of [0, 1]) {
    const g = fixture()
    const q = installed(g, 'shackleton_grid', 'hq')
    g.corp.badPub = temporary
    g.corp.hand.splice(0)
    let damage = 0
    advance(g.makeRun('hq'), (d) => {
      if (d.prompt === 'Do 4 meat damage?') {
        assert.equal(q.zone, 'installed')
        damage++
      }
      if (d.phase === 'access') return d.options.findIndex((o) => o.label.startsWith('Trash'))
    })
    assert.equal(damage, temporary)
    assert.equal(g.runner.hand.length, 5 - 4 * temporary)
    assert.equal(q.zone, 'discard')
    advance(g.makeRun('hq'))
    assert.equal(g.runner.hand.length, 5 - 4 * temporary)
  }
})
test('NRDB 1196 · Paying Funhouse’s unless clause preserves Shred for the next ice', () => {
  const g = fixture()
  installed(g, 'palisade', 'hq')
  installed(g, 'funhouse', 'hq')
  installed(g, 'perfect_recall', 'hq')
  const op = create(g, 'shred')
  let interventions = 0
  advance(g.play(op), (d) => {
    if (d.prompt === 'Enter Funhouse?') return 1
    if (d.prompt?.startsWith('Reveal and trash')) {
      interventions++
      assert.equal(g.run?.ice?.id, 'palisade')
      return 1
    }
  })
  assert.equal(interventions, 1)
  assert.ok(g.flags['success:hq'])
})
test('Aircheck cannot lose pool credits to Whitespace and can spend its remaining credits during the second run', () => {
  const g = fixture()
  installed(g, 'whitespace', 'hq')
  const money = installed(g, 'nico_campaign', 'new')
  const op = create(g, 'aircheck')
  g.corp.hand.splice(0)
  advance(g.play(op), (d) => {
    if (d.phase === 'access' && d.focus === money) {
      assert.equal(g.runner.credits, 19)
      assert.equal(g.money('runner'), 4)
      return d.options.findIndex((o) => o.label.startsWith('Trash'))
    }
  })
  assert.equal(g.runner.credits, 19)
  assert.equal(money.zone, 'discard')
  assert.equal(g.money('runner'), 19)
})
test('Reprise returning a host to HQ trashes its attached trojan and releases memory', () => {
  const g = fixture(),
    host = installed(g, 'palisade', 'hq'),
    trojan = installed(g, 'botulus')
  assert.equal(trojan.host, host)
  g.flags.steal = 1
  advance(g.play(create(g, 'reprise')), (d) => (d.prompt === 'Run a server?' ? 1 : 0))
  assert.equal(host.zone, 'hand')
  assert.equal(trojan.zone, 'discard')
  assert.equal(trojan.host, undefined)
  assert.equal(g.memory(), 0)
})
