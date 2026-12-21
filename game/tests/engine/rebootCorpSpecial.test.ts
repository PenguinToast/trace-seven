import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { reopen } from './restore.ts'
import { derez } from '../../engine/cards/shared/extras.ts'
import { rezFee } from '../../engine/rez.ts'
import { add, agenda, exercise, fixture, install, live, pass, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'

const patent = 'reboot_patent_acquisition'
const genesis = 'reboot_project_genesis'

test('The Reboot Greenhouse stays private until flipped and places five counters on the selected copy after recovery', () => {
  const identity = 'reboot_jinteki_biotech_life_imagined'
  const format = 'history:reboot-new_normal:'
  const g = new Match('biotech', { ...decks['starter-corp'], format, identity },
    { ...decks['starter-runner'], format }, undefined, undefined, true)
  step(g, 'keep')
  step(g, 'keep')
  const facility = g.project('corp').actions.find(a => a.label.includes('The Greenhouse'))!
  g.apply('corp', facility.key)
  assert.equal(g.project('corp').choices?.find(c => c.id === identity)?.effect, 'Place 5 advancement counters')
  for (const view of [g.project('runner'), g.frame().spectator!])
    assert.ok(!view.choices?.some(c => c.id === identity))
  const first = install(g, 'ice_wall', 'rd')
  const second = install(g, 'ice_wall', 'hq')
  step(g, 'ability', g.corp.identity)
  const target = g.project('corp').actions.find(a => a.card === first.uid)!
  const restored = reopen(g)
  for (const table of [g, restored]) table.apply('corp', target.key)
  assert.equal(first.counters.advancement, 5)
  assert.ok(!second.counters.advancement)
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.project('runner').corp.identity.face, 3)
  assert.deepEqual(restored.project('corp'), g.project('corp'))
})

test('Scoring Patent Acquisition installs Injunction. Derez retains the reverse, and its click returns the point without scoring again.', () => {
  const g = fixture()
  const p = agenda(g, patent)
  start(g)
  step(g, 'score', p)
  const restored = reopen(g)
  const hq = g.project('corp').actions.find(a => a.label === 'HQ')!
  for (const table of [g, restored]) table.apply('corp', hq.key)
  assert.deepEqual(restored.project('corp'), g.project('corp'))
  assert.equal(p.id, 'reboot_injunction')
  assert.ok(p.rezzed)
  assert.equal(g.subs(p).length, 2)
  assert.ok(!g.corp.scored.includes(p))
  exercise(derez(g, p))
  assert.equal(p.id, 'reboot_injunction')
  exercise(g.rez(p, Infinity))
  g.corp.clicks = 2
  use(g, p)
  assert.equal(p.id, patent)
  assert.ok(g.corp.scored.includes(p))
  assert.equal(g.flags.score, 1)
  assert.equal(g.corp.clicks, 1)

  const q = agenda(g, patent)
  exercise(g.score(q), pass)
  exercise(g.trashMany([q], 'runner'))
  assert.equal(q.id, patent)
  assert.ok(g.corp.discard.includes(q))
})

test('Project Genesis secretly chooses one reverse before drawing. Copies share the choice across zone changes.', () => {
  const corp = decks['starter-corp']
  const g = new Match('versions', { ...corp, cards: { ...corp.cards, [genesis]: 2 } }, decks['starter-runner'])
  const options = g.project('corp').actions
  const reverse = 'reboot_cocytus'
  const chosen = options.find(a => a.id === reverse)
  assert.ok(chosen)
  assert.equal(g.corp.hand.length, 0)
  const restored = reopen(g)
  restored.apply('corp', chosen.key)
  g.apply('corp', chosen.key)
  assert.equal(restored.corp.identity.marks.genesis, g.corp.identity.marks.genesis)
  assert.deepEqual(restored.project('corp'), g.project('corp'))
  assert.equal(g.corp.hand.length, 5)
  assert.ok(!JSON.stringify(g.project('runner')).includes(reverse))
  const copies = [...g.corp.deck, ...g.corp.hand].filter(p => p.id === genesis)
  assert.equal(copies.length, 2)
  for (const p of copies) {
    exercise(g.installAndRez(p, Infinity, undefined, 'new'))
    assert.equal(p.counters.power, 3)
    for (let n = 0; n < 3; n++) exercise(g.emit('turnStart'), d => pick(d, 'HQ', 'Decline'))
    assert.equal(p.id, reverse)
    assert.ok(p.rezzed && p.card.type === 'ice')
    exercise(g.uninstall(p, 'hand'))
    assert.equal(p.id, genesis)
  }
})

test('The Genesis asset recycles Archives and pays at turn start. Its upgrade damages only on runs at its server.', () => {
  const g = fixture()
  const archived = [add(g, 'hedge_fund', 'discard'), add(g, 'ice_wall', 'discard')]
  const left = add(g, 'hedge_fund', 'discard')
  const host = live(g, 'reboot_consolidation', 'hq')
  const p = live(g, genesis, 'host/' + host.uid)
  for (let i = 0; i < 3; ++i) exercise(g.emit('turnStart'), d => pick(d, /Consolidation/, ...archived))
  assert.equal(left.zone, 'discard')
  assert.equal(p.id, 'reboot_acheron')
  assert.equal(p.host, host)
  assert.ok(archived.every(p => g.corp.deck.includes(p)))
  const before = g.corp.credits
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, before + 1)
  live(g, 'reboot_phlegethon', 'hq')
  const grip = g.runner.hand.length
  const r = run(g)
  exercise(g.emit('runStart'))
  assert.equal(g.runner.hand.length, grip)
  r.server = 'hq'
  exercise(g.emit('runStart'))
  assert.equal(g.runner.hand.length, grip - 2)
})

test('Iris Capital installs Consolidation before drawing. Only eligible assets occupy its discounted slots.', () => {
  const g = new Match('iris', { ...decks['starter-corp'], identity: 'reboot_iris_capital_trading_tomorrow' }, decks['starter-runner'])
  assert.equal(g.corp.hand.length, 0)
  const hq = g.project('corp').actions.find(a => a.label.includes('HQ'))
  assert.ok(hq)
  const restored = reopen(g)
  restored.apply('corp', hq.key)
  g.apply('corp', hq.key)
  assert.deepEqual(restored.project('corp'), g.project('corp'))
  const p = g.installed('corp').find(q => q.id === 'reboot_consolidation')!
  assert.ok(p.rezzed)
  assert.equal(p.server, 'hq')
  const site = 'host/' + p.uid
  for (const id of ['hostile_takeover', 'snare', 'chairman_hiro']) {
    assert.ok(!g.destinations(add(g, id)).some(s => 'hostUid' in s && s.hostUid === p.uid))
  }
  for (const id of ['pad_campaign', 'adonis_campaign']) {
    const asset = add(g, id)
    exercise(g.install(asset, site), pass)
    assert.equal(asset.host, p)
    assert.equal(rezFee(g, asset), asset.card.cost! - 1)
  }
  assert.ok(!g.destinations(add(g, 'pad_campaign')).some(s => 'hostUid' in s && s.hostUid === p.uid))
  const r = run(g)
  const accessed = r.accessed
  exercise(g.access(p))
  assert.equal(r.accessed, accessed)
  exercise(g.trashMany([p], 'runner'))
  exercise(derez(g, p))
  exercise(g.uninstall(p, 'hand'))
  assert.ok(p.rezzed && p.zone === 'installed')
  assert.equal(g.hosted(p).length, 2)
})
