import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { cards, decks } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import type { Piece, Flow, Decision } from '../../engine/api.ts'

function game() {
  const g = new Match('scoring', decks.built, decks.docklands)
  return g
}
function make(g: Match, id: string, zone: 'deck' | 'hand' | 'discard' = 'hand') {
  const t: Piece = {
    uid: id,
    owner: 'corp',
    card: cards[id],
    id,
    zone,
    marks: {},
    counters: {},
    installed: -1,
    faceup: false,
    rezzed: false,
  }
  g.corp[zone].unshift(t)
  return t
}
function resolve(flow: Flow, decision: (d: Decision) => number = () => 0) {
  let step = flow.next()
  for (let i = 0; !step.done; i++) {
    assert(i < 40, 'resolution stalled')
    const n = decision(step.value)
    assert(step.value.options[n])
    step = flow.next(n)
  }
}
function awards(g: Match, side: 'corp' | 'runner') {
  return (g.project(side).events ?? []).flatMap(e =>
    e.kind === 'score' || e.kind === 'steal' ? [[e.kind, e.uid, e.from, e.points]] : [])
}

test('NRDB 425, 424 · delayed agenda points do not award an early win', () => {
  const g = game()
  g.runner.extraPoints = 4
  const t = make(g, 'project_vacheron', 'deck')
  resolve(g.access(t))
  assert.equal(g.runner.points, 4)
  assert.equal(t.counters.agenda, 4)
  assert.deepEqual(awards(g, 'corp'), [['steal', t.uid, 'rd', 0]])
  g.active = 'runner'
  for (let i = 0; i < 3; i++) resolve(g.emit('turnStart'))
  assert.equal(g.winner, undefined)
  assert.throws(() => resolve(g.emit('turnStart')))
  assert.equal(g.winner, 'runner')
  for (const side of ['corp', 'runner'] as const) {
    const countdown = g.project(side).log.filter(line => line.includes(t.card.title) && line.includes('agenda counter'))
    assert.deepEqual(countdown, [3, 2, 1, 0].map(n => `${t.card.title} · −1 agenda counter (${n} total)`))
  }
  assert.deepEqual(awards(g, 'runner'), [['steal', t.uid, 'rd', 0]])

  const h = game()
  const immediate = make(h, 'project_vacheron', 'discard')
  resolve(h.access(immediate))
  assert.equal(h.runner.points, 3)
  assert.ok(!h.project('runner').log.some(line => line.includes('agenda counter')))
  assert.deepEqual(awards(h, 'runner'), [['steal', immediate.uid, 'archives', 3]])
  const qualifier = make(h, 'megaprix_qualifier')
  resolve(h.access(qualifier))
  qualifier.counters.agenda = 1
  assert.equal(h.mod('points', qualifier), 0)
})
test('NRDB 1331 · an optional agenda cost preserves the R&D secret on decline', () => {
  const g = game(),
    q = make(g, 'melies_city_luxury_line', 'deck')
  g.runner.clicks = 1
  resolve(g.access(q), (d) => d.options.findIndex((o) => o.label === 'Leave card'))
  assert(!g.project('corp').log.join(' ').includes(q.card.title))
  assert.deepEqual(awards(g, 'corp'), [])
  assert.equal(g.runner.clicks, 1)
  resolve(g.access(q))
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.points, 3)
})

test('Stealing Let Them Dream from HQ publishes its reduced value but no other HQ cards', () => {
  const g = game()
  const hidden = make(g, 'offworld_office')
  const stolen = make(g, 'let_them_dream')
  resolve(g.access(stolen))
  for (const side of ['corp', 'runner'] as const) {
    const view = g.project(side)
    assert.equal(view.runner.points, 1)
    assert.deepEqual(awards(g, side), [['steal', view.runner.scored[0].uid, 'hq', 1]])
    assert.ok(view.log.includes('Runner steals Let Them Dream · 1 point'))
  }
  const runner = g.project('runner')
  assert.ok(!JSON.stringify(runner.events).includes(hidden.uid))
  assert.ok(!runner.corp.hand.some(f => f.uid === hidden.uid))
})

test('Each copy has its own score event, including the winning agenda before score abilities fire', () => {
  const g = game()
  g.corp.extraPoints = 3
  const agendas = [0, 1].map(() => {
    const p = make(g, 'offworld_office')
    resolve(g.install(p, 'new'))
    p.counters.advancement = g.advancement(p)
    return { p, source: p.server }
  })
  const credits = g.corp.credits
  resolve(g.score(agendas[0].p))
  assert.throws(() => resolve(g.score(agendas[1].p)))
  assert.equal(g.winner, 'corp')
  assert.equal(g.corp.points, 7)
  assert.equal(g.corp.credits, credits + 7)
  for (const side of ['corp', 'runner'] as const) {
    const scored = g.project(side).corp.scored
    assert.notEqual(scored[0].uid, scored[1].uid)
    assert.deepEqual(awards(g, side), scored.map((f, i) => ['score', f.uid, agendas[i].source, 2]))
  }
})
test('NRDB 1043, 1042 · reveal an unrezzable agenda or ice installed through Eminent Domain', () => {
  const g = game(),
    p = make(g, 'eminent_domain'),
    q = make(g, 'greenmail', 'deck')
  const select = (d: Decision) =>
    Math.max(
      0,
      d.options.findIndex((x) => x.id === q.id),
    )
  resolve(registry[p.id].score!(g, p), select)
  assert.equal(q.zone, 'installed')
  assert(g.project('runner').log.includes('corp reveals Greenmail'))
  const ice = make(g, 'biawak')
  g.corp.clicks = 3
  resolve(registry[p.id].handAbilities!(g, p, 'corp', 'action')[0].exec!(), (d) =>
    Math.max(
      0,
      d.options.findIndex((a) => a.card === ice.uid),
    ),
  )
  assert.equal(ice.zone, 'installed')
  assert(!ice.rezzed)
  assert(g.project('runner').log.some((x) => x.includes('reveals ' + ice.card.title)))
})
test('NRDB 450, 697, 1364 · scoring with empty virus counters, insufficient credits or excess advances', () => {
  const g = game()
  const score = (id: string) => {
    const p = make(g, id)
    resolve(g.install(p, 'new'))
    p.counters.advancement = g.advancement(p) + 1
    resolve(g.score(p))
    return p
  }
  const pool = g.corp.credits
  score('cyberdex_sandbox')
  assert.equal(g.corp.credits, pool + 4)
  score('artificial_cryptocrash')
  assert.equal(g.runner.credits, 0)
  const p = score('sacrifice_zone_expansion')
  assert.equal(p.counters.advancement, undefined)
})
test('NRDB 445 · a blocked success still breaches and allows steals', () => {
  const g = game()
  const p = make(g, 'transport_monopoly')
  g.move(p, 'scored')
  p.counters.agenda = 2
  make(g, 'greenmail', 'deck')
  g.active = 'runner'
  g.serial = 2
  resolve(g.makeRun('rd'), (d) => {
    const index = d.options.findIndex((o) => o.label === 'Prevent successful run')
    return index >= 0
      ? index
      : Math.max(
          0,
          d.options.findIndex((o) => o.kind === 'continue'),
        )
  })
  assert.equal(g.runner.points, 1)
  assert(!g.flags.success)
})

test('NRDB 1333 1334 · Perfect Recall survives its source but cannot stop a blind trash', () => {
  const g = game()
  const upgrade = make(g, 'perfect_recall')
  const target = make(g, 'palisade')
  resolve(g.install(upgrade, 'hq', Infinity))
  resolve(g.rez(upgrade, Infinity))
  g.active = 'runner'
  g.run = {
    server: 'hq',
    phase: 'initiation',
    position: 0,
    subs: [],
    successful: false,
    ended: false,
    accessed: 0,
    stolen: 0,
    extra: 0,
    credits: 0,
    boosts: {},
    flags: {},
  }
  resolve(registry[upgrade.id].abilities!(g, upgrade, 'corp', 'initiation')[0].exec!(), (d) =>
    d.options.findIndex((o) => o.id === target.id),
  )
  resolve(g.trashMany([upgrade], 'runner', 'faceup'))
  const visible = make(g, 'palisade')
  resolve(g.install(visible, 'hq', Infinity))
  resolve(g.rez(visible, Infinity))
  resolve(g.trashMany([target, visible], 'runner'))
  assert.equal(visible.zone, 'installed')
  assert.equal(target.zone, 'discard')
})
