import test from 'node:test'
import { reopen } from './restore.ts'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { add, agenda, exercise, fixture, identity, install, live, pass, pick, run, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'

test('Reboot Haarpsichord excludes Archives from both the first and later steals', () => {
  for (const prefix of ['', 'reboot_']) {
    const g = fixture()
    identity(g, prefix + 'haarpsichord_studios_entertainment_unleashed')
    const a = add(g, 'hostile_takeover', 'discard'), b = add(g, 'hostile_takeover')
    const c = add(g, 'hostile_takeover', 'discard'), d = add(g, 'hostile_takeover', 'deck')
    exercise(g.agenda(a, 'runner'))
    assert.equal(g.mod('noSteal', b), prefix ? 0 : 1)
    if (!prefix) continue
    exercise(g.agenda(b, 'runner'))
    assert.equal(g.mod('noSteal', c), 0)
    assert.equal(g.mod('noSteal', d), 1)
  }
})

test('Only the original AstroScript can advance a fresh install', () => {
  for (const prefix of ['', 'reboot_']) {
    const g = fixture(), source = scored(g, prefix + 'astroscript_pilot_program', 1)
    const old = install(g, 'ice_wall', 'rd')
    old.installed = g.serial - 1
    const fresh = install(g, 'project_atlas', 'new')
    use(g, source, d => pick(d, fresh, old))
    assert.equal((prefix ? old : fresh).counters.advancement, 1)
    assert.equal(source.counters.agenda, 0)
  }
})

test('Reboot 24/7 forfeits three agendas during resolution and replays a surviving score only on full payment', () => {
  for (const n of [2, 4]) {
    const g = fixture()
    const targets = Array.from({length: n - 1}, () => scored(g, 'domestic_sleepers'))
    const news = scored(g, 'reboot_breaking_news')
    const op = add(g, 'reboot_24_7_news_cycle')
    exercise(g.operation(op), d => pick(d, ...targets, news))
    assert.ok(targets.every(t => t.marks.removed))
    assert.equal(g.corp.scored.length, n === 4 ? 1 : 0)
    assert.equal(g.runner.tags, n === 4 ? 1 : 0)
  }
})

test('Reboot agenda rewards select up to two cards and ignore additional rez costs', () => {
  const g = fixture()
  const a = install(g, 'archer', 'rd'), b = install(g, 'archer', 'hq'), c = install(g, 'archer', 'archives')
  const reward = agenda(g, 'reboot_priority_requisition')
  g.corp.credits = 0
  exercise(registry[reward.id].score!(g, reward), pass)
  assert.ok(!a.rezzed && !b.rezzed && !c.rezzed)
  exercise(g.score(reward), d => pick(d, a, b))
  assert.ok(a.rezzed && b.rezzed && !c.rezzed && g.corp.scored.includes(reward))
  const x = add(g, 'pad_campaign'), y = add(g, 'pad_campaign', 'discard')
  exercise(g.score(agenda(g, 'reboot_license_acquisition')), d => pick(d, x, y, /New remote/i))
  assert.ok(x.rezzed && y.rezzed)
  assert.equal(g.corp.credits, 0)
})

test('Reboot Genetic Resequencing adds counters to each scored agenda, including itself', () => {
  const g = fixture(), atlas = scored(g, 'project_atlas', 2), gene = agenda(g, 'reboot_genetic_resequencing')
  exercise(registry[gene.id].score!(g, gene), pass)
  assert.equal(atlas.counters.agenda, 2)
  exercise(g.score(gene))
  assert.equal(atlas.counters.agenda, 3)
  assert.equal(gene.counters.agenda, 1)
})

test('Reboot Beta Test and Diagnostics leave the third card alone', () => {
  for (const id of ['reboot_accelerated_beta_test', 'reboot_accelerated_diagnostics']) {
    const g = fixture()
    const third = add(g, 'hedge_fund', 'deck'), second = add(g, 'pad_campaign', 'deck'), first = add(g, 'pad_campaign', 'deck')
    const p = add(g, id)
    exercise((registry[id].play ?? registry[id].score)!(g, p), d => pick(d, 'Yes'))
    assert.equal(g.corp.deck[0], third)
    assert.ok(g.corp.discard.includes(first) && g.corp.discard.includes(second))
  }
})

test('Reboot operations and score effects change income, draws and counter quantities', () => {
  for (const [id, credits, draws] of [
    ['green_level_clearance', 3, 2], ['blue_level_clearance', 6, 2], ['successful_demonstration', 8, 0],
  ] as const) {
    const g = fixture(), p = add(g, 'reboot_' + id)
    const before = g.corp.credits, cards = g.corp.hand.length
    exercise(registry[p.id].play!(g, p))
    assert.equal(g.corp.credits - before, credits, id)
    assert.equal(g.corp.hand.length - cards, draws, id)
  }
  for (const [id, counters] of [
    ['braintrust', 2], ['project_wotan', 6], ['firmware_updates', 5], ['executive_retreat', 2],
  ] as const) {
    const g = fixture(), p = agenda(g, 'reboot_' + id)
    if (id === 'braintrust') p.counters.advancement = 5
    exercise(g.score(p))
    assert.equal(p.counters.agenda, counters, id)
  }
})

test('Reboot trace subroutines use the changed bases and the existing trace window', () => {
  for (const [id, base] of Object.entries({
    matrix_analyzer: 4, draco: 3, burke_bugs: 4, data_hound: 6, snoop: 5, sagittarius: 4, gemini: 4, checkpoint: 7,
  })) {
    const g = fixture(), p = live(g, 'reboot_' + id, 'rd')
    run(g).ice = p
    const step = g.subs(p)[0].effect(g, p).next()
    assert.ok(!step.done, id)
    assert.equal(g.flags.trace, base, id)
  }
})

test('Reboot Hudson stops all access without ending the run', () => {
  const g = fixture(), p = live(g, 'reboot_hudson_1_0', 'rd'), r = run(g)
  r.ice = p
  exercise(g.subs(p)[0].effect(g, p))
  assert.equal(g.run, r)
  assert.equal(r.flags.noAccess, 1)
})

test('Reboot IT Department limits boosts independently of its click ability', () => {
  const g = fixture(), dept = live(g, 'reboot_it_department'), wall = live(g, 'ice_wall', 'hq')
  g.corp.clicks = 3
  dept.counters.power = 4
  const available = () => registry[dept.id].abilities!(g, dept, 'corp', 'action').length
  const strength = g.strength(wall)
  use(g, dept)
  assert.equal(available(), 2)
  use(g, dept, d => pick(d, wall), 1)
  assert.equal(g.strength(wall), strength + 5)
  assert.equal(available(), 1)
  g.serial++
  assert.equal(g.strength(wall), strength)
  assert.equal(available(), 2)
})

test('Reboot Constellation Protocol transfers a chosen quantity of up to three counters', () => {
  const g = fixture(), p = live(g, 'reboot_constellation_protocol')
  const source = install(g, 'ice_wall', 'hq'), target = install(g, 'ice_wall', 'rd')
  source.counters.advancement = 4
  const skipped = registry[p.id].on!.turnStart!(g, p)
  const offer = skipped.next()
  assert.ok(!offer.done)
  assert.ok(skipped.next(pass(offer.value)).done)
  exercise(registry[p.id].on!.turnStart!(g, p), d => pick(d, source, target, '0'))
  assert.equal(source.counters.advancement, 4)
  exercise(registry[p.id].on!.turnStart!(g, p), d => pick(d, source, target, '3'))
  assert.equal(source.counters.advancement, 1)
  assert.equal(target.counters.advancement, 3)
})

test('Reboot search rewards add both selections and Hades orders both returns', () => {
  const g = fixture(), p = agenda(g, 'reboot_the_future_is_now')
  const a = add(g, 'ice_wall', 'deck'), b = add(g, 'hedge_fund', 'deck')
  const hq = g.corp.hand.length
  exercise(registry[p.id].score!(g, p), pass)
  assert.equal(g.corp.hand.length, hq)
  exercise(g.score(p), d => pick(d, a, b))
  assert.ok(g.corp.hand.includes(a) && g.corp.hand.includes(b))
  g.move(a, 'discard')
  g.move(b, 'discard')
  const hades = scored(g, 'reboot_hades_fragment')
  exercise(registry[hades.id].on!.turnStart!(g, hades), pass)
  assert.ok(g.corp.discard.includes(a) && g.corp.discard.includes(b))
  exercise(registry[hades.id].on!.turnStart!(g, hades), d => pick(d, a, b))
  assert.deepEqual(g.corp.deck.slice(-2), [a, b])
})

test('Reboot Aggressive Negotiation requires a score and adds both chosen copies to HQ', () => {
  const g = fixture()
  start(g)
  const op = add(g, 'reboot_aggressive_negotiation')
  const a = add(g, 'ice_wall', 'deck'), b = add(g, 'ice_wall', 'deck')
  assert.equal(g.canPlay(op), false)
  exercise(g.score(agenda(g, 'project_atlas')))
  assert.ok(g.canPlay(op))
  exercise(g.play(op), d => pick(d, a, b))
  assert.ok(g.corp.hand.includes(a) && g.corp.hand.includes(b))
})

test('Reboot Character Assassination can leave resources alone or trash two through prevention', () => {
  for (const n of [0, 1, 2]) {
    const g = fixture()
    const shield = install(g, 'fall_guy')
    const targets = [install(g, 'daily_casts'), install(g, 'kati_jones')]
    exercise(g.score(agenda(g, 'reboot_character_assassination')), d => {
      const target = targets.slice(0, n).find(t => d.options.some(o => o.card === t.uid))
      assert.equal(d.side, 'corp')
      return target ? pick(d, target) : pass(d)
    })
    assert.equal(shield.zone, 'installed')
    for (const [i, t] of targets.entries()) assert.equal(t.zone, i < n ? 'discard' : 'installed')
  }
})

test('Reboot Veterans Program can remove zero to three bad publicity up to the current total', () => {
  for (const [badPub, remove] of [[2, 0], [2, 1], [4, 3]]) {
    const g = fixture()
    g.corp.badPub = badPub
    exercise(g.score(agenda(g, 'reboot_veterans_program')), d => {
      assert.equal(d.options.length, Math.min(3, badPub) + 1)
      return remove
    })
    assert.equal(g.corp.badPub, badPub - remove)
  }
})

test('Restoring a Reboot trace retains its print and the original private stack-ordering procedure', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  live(g, 'reboot_data_hound', 'rd')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (let i = 0; !g.project(g.actingSeat).traceBid && i < 10; i++) step(g, 'continue')
  const cards = g.runner.deck.slice(0, 4).map(t => t.id)
  const answer = (index: number) => {
    g = reopen(g)
    g.apply(g.actingSeat, g.project(g.actingSeat).actions[index].key)
  }
  answer(0)
  answer(3)
  assert.equal(g.project('corp').actions.length, 3)
  assert.equal(g.project('runner').actions.length, 0)
  answer(0)
  answer(1)
  assert.deepEqual(g.runner.deck.slice(0, 3).map(t => t.id), [cards[2], cards[1], cards[3]])
})

test('An inherited additional rez cost can resume while choosing which agenda to forfeit', () => {
  let g = fixture()
  g.active = 'runner'
  const ice = install(g, 'reboot_enforcer_1_0', 'hq')
  const keep = scored(g, 'project_beale'), spend = scored(g, 'hostile_takeover')
  g.corp.credits = 10
  g.apply('runner', 'stop/approach-ice/always')
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  step(g, 'continue')
  step(g, 'rez', ice)
  g = reopen(g)
  g.apply('corp', g.project('corp').actions.find(a => a.card === spend.uid)!.key)
  assert.ok(g.servers.find(s => s.id === 'hq')!.ice[0].rezzed)
  assert.deepEqual(g.corp.scored.map(t => t.uid), [keep.uid])
})

test('A batch of forfeits leaves the score area before the first reaction, preserving each point value', () => {
  const g = fixture()
  identity(g, 'jemison_astronautics_sacrifice_audacity_success')
  const wall = install(g, 'ice_wall', 'rd')
  const targets = ['domestic_sleepers', 'hostile_takeover', 'project_beale'].map(id => scored(g, id))
  const p = add(g, 'reboot_24_7_news_cycle')
  exercise(g.operation(p), d => {
    if (d.options.some(o => o.card === wall.uid)) assert.ok(targets.every(t => t.marks.removed))
    return pick(d, ...targets, wall)
  })
  assert.equal(wall.counters.advancement, 6)
})
