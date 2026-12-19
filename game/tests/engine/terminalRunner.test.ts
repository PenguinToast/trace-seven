import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import {
  add,
  activate,
  exercise,
  fixture,
  identity,
  install,
  pass,
  pick,
  run,
  start,
  step,
  use,
} from '../rulings/corpRulingsHelpers.ts'
import { registry } from '../../engine/api.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { reopen } from './restore.ts'
import { canRez } from '../../engine/rez.ts'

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

test('NRDB 205 · Ayla sets aside cards privately before the opening hand and keeps them through a mulligan', () => {
  const g = new Match('ayla', decks['starter-corp'], {
    ...decks['starter-runner'],
    identity: 'ayla_bios_rahim_simulant_specialist',
  })
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.hosted(g.runner.identity).length, 6)
  const h = reopen(g)
  for (const x of [h, g]) {
    const pool = x.hosted(x.runner.identity)
    const back = [pool[1], pool[3]]
    for (const card of back) {
      const actions = x.project('runner').actions
      x.apply('runner', (actions.find(a => a.card === card.uid) ?? actions[0]).key)
    }
    assert.deepEqual(x.hosted(x.runner.identity), pool.filter(card => !back.includes(card)))
    assert.equal(x.runner.hand.length, 5)
    const aside = x.hosted(x.runner.identity)
    step(x, 'keep')
    step(x, 'mulligan')
    assert.deepEqual(x.hosted(x.runner.identity), aside)
    assert.equal(x.runner.hand.length, 5)
    x.active = 'runner'
    x.runner.clicks = 4
    const t = x.hosted(x.runner.identity)[0]
    use(x, x.runner.identity, d => pick(d, t))
    assert.equal(t.zone, 'hand')
    assert.equal(x.hosted(x.runner.identity).length, 3)
  }
})
test('Steve returns the card the Corp spared and Polyhistor forces both players to draw', () => {
  const g = runner()
  identity(g, 'steve_cambridge_master_grifter')
  install(g, 'polyhistor')
  const a = add(g, 'sure_gamble', 'discard'),
    b = add(g, 'corroder', 'discard')
  exercise(g.makeRun('hq'), d => (d.options.some(o => o.card === a.uid || o.card === b.uid) ? pick(d, a, b) : yes(d)))
  assert.equal(a.marks.removed, 1)
  assert.equal(b.zone, 'hand')
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.corp.hand.length, 1)
})
test('Careful Planning locks a remote, Brute Force pays X for ice and SYN lets Corp discard or draw', () => {
  const g = runner(),
    asset = install(g, 'pad_campaign', 'new')
  exercise(g.play(add(g, 'careful_planning')), d => pick(d, asset))
  assert.ok(!canRez(g, asset))
  const wall = install(g, 'ice_wall', 'rd')
  activate(g, wall)
  exercise(g.play(add(g, 'brute_force_hack')), d => pick(d, wall, '1', /^1₡/))
  assert.ok(!wall.rezzed)
  const a = add(g, 'hedge_fund'),
    b = add(g, 'hedge_fund')
  exercise(g.play(add(g, 'syn_attack')), d => pick(d, /^Discard/, a, b))
  assert.equal(g.corp.hand.length, 0)
  exercise(g.play(add(g, 'syn_attack')))
  assert.equal(g.corp.hand.length, 4)
})
test('Spear Phishing bypasses innermost ice and Charlatan pays to bypass approached ice', () => {
  const g = runner(),
    wall = install(g, 'ice_wall', 'hq')
  activate(g, wall)
  exercise(g.play(add(g, 'spear_phishing')), d => (d.phase === 'choice' ? pick(d, 'HQ') : pass(d)))
  const charlatan = install(g, 'charlatan'),
    credits = g.runner.credits
  use(g, charlatan, d => (d.options.some(o => o.label === 'HQ') ? pick(d, 'HQ') : yes(d)))
  assert.equal(g.flags['success:hq'], 2)
  assert.equal(g.runner.credits, credits - 1)
})
test('Maxwell becomes available immediately after a successful HQ run', () => {
  const g = runner(),
    m = install(g, 'maxwell_james')
  const asset = install(g, 'pad_campaign', 'new'),
    t = install(g, 'ice_wall', asset.server)
  activate(g, t)
  exercise(g.makeRun('hq'), pass)
  use(g, m, d => pick(d, t))
  assert.ok(!t.rezzed)
})
test('NRDB 208 · Dhegdheer saves credits and MU, Egret adds all classes, and unused MU adds R&D accesses', () => {
  const g = runner(),
    t = install(g, 'ice_wall', 'hq')
  activate(g, t)
  install(g, 'egret')
  assert.ok(g.subtype(t, 'sentry') && g.subtype(t, 'code gate'))
  const h = install(g, 'dhegdheer'),
    b = add(g, 'corroder')
  const used = g.memory()
  exercise(g.install(b), d => pick(d, h, /Dhegdheer/))
  assert.equal(b.host, h)
  assert.equal(g.memory(), used)
  assert.equal(g.runner.credits, 29)
  install(g, 'llds_memory_diamond')
  assert.equal(g.handSize('runner'), 6)
  add(g, 'project_atlas', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.play(add(g, 'deep_data_mining')), pass)
  assert.equal(g.runner.points, 2)
})
test('Levy reveals the top four, retrieves a program and orders the rest at the bottom', () => {
  const g = runner(),
    lab = install(g, 'levy_advanced_research_lab')
  const a = add(g, 'sure_gamble', 'deck'),
    b = add(g, 'corroder', 'deck'),
    c = add(g, 'ubax', 'deck'),
    q = add(g, 'process_automation', 'deck')
  use(g, lab, d => pick(d, b, c, a, q))
  assert.equal(b.zone, 'hand')
  assert.deepEqual(g.runner.deck.slice(-3), [c, a, q])
})
test('Officer Frank requires meat damage and Dean Lister follows changes to grip size', () => {
  const g = runner(),
    f = install(g, 'officer_frank'),
    d = install(g, 'dean_lister'),
    b = install(g, 'corroder')
  assert.equal(registry[f.id].abilities!(g, f, 'runner', 'action').length, 0)
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  add(g, 'sure_gamble')
  exercise(g.damage(1, 'meat'))
  use(g, f)
  assert.equal(g.corp.hand.length, 0)
  run(g)
  use(g, d, k => pick(k, b))
  exercise(g.draw('runner', 3))
  assert.equal(g.strength(b), 5)
})
test('The Shadow Net forfeits a stolen agenda to replay a costly event without funds', () => {
  const g = runner(),
    s = install(g, 'the_shadow_net'),
    t = add(g, 'project_atlas')
  g.addToScore(t, 'runner')
  const gamble = add(g, 'sure_gamble', 'discard')
  g.runner.credits = 0
  use(g, s, d => pick(d, t, gamble))
  assert.equal(g.runner.credits, 9)
  assert.equal(g.runner.points, 0)
})
test('Ubax, the district and automation add their own draws', () => {
  const g = fixture()
  g.active = 'runner'
  install(g, 'ubax')
  install(g, 'laguna_velasco_district')
  const e = add(g, 'process_automation'),
    before = g.runner.hand.length
  start(g)
  step(g, 'draw')
  step(g, 'play', e)
  assert.equal(g.runner.hand.length, before + 3)
})

test('Taking a click action closes Maxwell’s paid window even on a combined menu', () => {
  const g = fixture()
  g.active = 'runner'
  const m = install(g, 'maxwell_james')
  activate(g, install(g, 'ice_wall', install(g, 'pad_campaign', 'new').server))
  start(g)
  const route = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  g.apply('runner', route.key)
  while (g.run) {
    const v = g.project(g.project('runner').decision)
    g.apply(v.side, (v.actions.find(o => /^(Pass|Continue|Approach|Leave)/.test(o.label)) ?? v.actions[0]).key)
  }
  assert.ok(g.project('runner').actions.some(o => o.card === m.uid))
  step(g, 'draw')
  assert.ok(!g.project('runner').actions.some(o => o.card === m.uid))
})

test('Ignoring the cost of Brute Force Hack makes X zero and waives the additional click', () => {
  const g = runner(),
    s = install(g, 'the_shadow_net'),
    wall = install(g, 'ice_wall', 'rd')
  activate(g, wall)
  const a = add(g, 'project_atlas')
  g.addToScore(a, 'runner')
  const e = add(g, 'brute_force_hack', 'discard')
  g.runner.clicks = 1
  use(g, s, d => pick(d, a, e, '1'))
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.credits, 30)
  assert.ok(wall.rezzed)
})
