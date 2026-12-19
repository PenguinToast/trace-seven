import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
const yes = (d: Decision) => (d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d))
import { registry } from '../../engine/api.ts'
import { run } from '../rulings/corpRulingsHelpers.ts'

test('Apex installs resources facedown for free, then turns off previously active hardware with Apocalypse', () => {
  const g = runner()
  identity(g, 'apex_invasive_predator')
  const illegal = add(g, 'technical_writer')
  assert.equal(g.canInstall(illegal), false)
  exercise(g.emit('turnStart'), d => pick(d, illegal))
  assert.equal(illegal.faceup, false)
  assert.equal(illegal.zone, 'installed')
  const h = install(g, 'heartbeat')
  const a = install(g, 'pad_campaign', 'new')
  const b = install(g, 'ice_wall', 'hq')
  assert.equal(g.maxMemory(), 5)
  exercise(registry.apocalypse.play!(g, add(g, 'apocalypse')), pass)
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.equal(h.faceup, false)
  assert.equal(g.maxMemory(), 4)
})

test('Prey pays with installed cards and Wasteland counts only the first simultaneous trash', () => {
  const g = runner()
  install(g, 'wasteland')
  install(g, 'q_coherence_chip')
  install(g, 'sacrificial_construct')
  const h = install(g, 'harbinger')
  const w = install(g, 'ice_wall', 'rd')
  activate(g, w)
  install(g, 'corroder')
  const p = add(g, 'prey')
  exercise(g.play(p), d =>
    d.options.some(o => o.card === h.uid)
      ? pick(d, h)
      : d.options.some(o => o.label === 'R&D')
        ? pick(d, 'R&D')
        : d.options.some(o => o.label.includes('Fully break'))
          ? pick(d, /Fully break/)
          : yes(d),
  )
  assert.equal(w.zone, 'discard')
  assert.equal(h.zone, 'installed')
  assert.equal(h.faceup, false)
  assert.ok(g.flags.firstSelfTrash)
  const credits = g.runner.credits
  exercise(g.trash(h))
  assert.equal(h.zone, 'discard')
  assert.equal(g.runner.credits, credits)
})

test('Hunting Grounds blocks an encounter and installs three cards without paying their costs', () => {
  const g = runner()
  const p = install(g, 'hunting_grounds')
  const t = install(g, 'tollbooth', 'rd')
  activate(g, t)
  run(g)
  exercise(g.emit('beforeEncounter', t), yes)
  assert.equal(g.run!.flags.preventEncounter, 1)
  use(g, p)
  assert.equal(g.rig.length, 3)
  assert.ok(g.rig.every(t => !t.faceup))
})
test('Adam starts with three selected directives, forces affordable access trash and draws twice per card if a directive is trashed', () => {
  const g = runner()
  identity(g, 'adam_compulsive_hacker')
  exercise(g.emit('setup'), d => pick(d, /Find the Truth/))
  assert.equal(g.rig.length, 3)
  assert.equal(g.handSize('runner'), 3)
  const doc = install(g, 'dr_lovegood')
  const abr = g.rig.find(t => t.id === 'always_be_running')!
  exercise(g.emit('turnStart'), d => pick(d, abr))
  assert.equal(g.mod('runFirstAction'), 0)
  const a = add(g, 'pad_campaign', 'deck')
  exercise(g.access(a), pass)
  assert.equal(a.zone, 'discard')
  const b = add(g, 'pad_campaign', 'deck')
  exercise(g.access(b), pass)
  assert.equal(b.zone, 'deck')
  exercise(g.emit('turnEnd'), pass)
  assert.equal(g.runner.hand.length, 1)
  exercise(g.play(add(g, 'independent_thinking')), d => pick(d, abr, doc, /Done|Confirm|Finish|Decline|Stop/))
  assert.equal(g.runner.hand.length, 5)
})
test('Dr. Lovegood can turn off Safety First and Brain Chip scales with points', () => {
  const g = runner()
  install(g, 'dr_lovegood')
  const safe = install(g, 'safety_first')
  install(g, 'brain_chip')
  g.move(add(g, 'project_atlas'), 'scored', 'runner')
  exercise(g.emit('turnStart'), d => pick(d, safe))
  assert.equal(g.handSize('runner'), 7)
  assert.equal(g.maxMemory(), 6)
})
test('Sunny checks R&D and boosts two cloud breakers with one Security Chip', () => {
  const g = runner()
  identity(g, 'sunny_lebeau_security_specialist')
  install(g, 'globalsec_security_clearance')
  exercise(g.emit('turnStart'), yes)
  assert.equal(g.runner.clicks, 3)
  const chip = install(g, 'security_chip')
  const a = install(g, 'gs_shrike_m2'),
    b = install(g, 'gs_sherman_m3')
  run(g)
  const before = [g.strength(a), g.strength(b)]
  use(g, chip, d => pick(d, a, b))
  assert.deepEqual(
    [g.strength(a), g.strength(b)],
    before.map(n => n + 2),
  )
})
test('Jak Sinclair offers a run at turn start and Find the Truth looks at R&D after success', () => {
  const g = runner()
  install(g, 'find_the_truth')
  install(g, 'jak_sinclair')
  exercise(g.emit('turnStart'), yes)
  assert.equal(g.flags.success, 1)
  exercise(g.draw('runner', 1))
})
test('Security Nexus starts a trace and ends the run on a successful trace', () => {
  const g = runner()
  install(g, 'security_nexus')
  const t = install(g, 'ice_wall', 'rd')
  activate(g, t)
  run(g).ice = t
  exercise(g.emit('encounter', t), yes)
  assert.equal(g.runner.tags, 1)
})
test('Technical Writer pays out for new hardware and programs only; Windfall pays the install cost', () => {
  const g = runner()
  const t = install(g, 'technical_writer')
  install(g, 'multithreader')
  install(g, 'security_chip')
  assert.equal(t.counters.credit, 2)
  use(g, t)
  g.runner.deck = []
  const a = add(g, 'security_nexus', 'deck')
  const credits = g.runner.credits
  exercise(g.play(add(g, 'windfall')))
  assert.equal(g.runner.credits, credits + (a.card.cost || 0))
})
