import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, exercise, fixture, identity, idx, pick, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

const precision = 'haas_bioroid_precision_design'

test('Precision Design goes straight to Archives when scoring Ingatan, with or without excess', () => {
  for (const excess of [0, 2]) {
    const g = fixture()
    identity(g, precision)
    const archived = add(g, 'hedge_fund', 'discard')
    const project = agenda(g, 'project_ingatan')
    project.counters.advancement += excess
    start(g)
    step(g, 'score', project)
    assert.match(g.project('corp').prompt!, /Archives to HQ/)
    assert.equal(project.counters.agenda, excess)
    assert.ok(g.project('corp').actions.some(a => a.label === 'Decline'))
    step(g, 'select', archived)
    assert.equal(archived.zone, 'hand')
    assert.ok(g.corp.scored.includes(project))
  }
})

test('No-target scores keep the optional recovery without asking for order', () => {
  for (const id of ['sds_drone_deployment', 'above_the_law', 'send_a_message', 'megaprix_qualifier']) {
    const g = fixture()
    const design = identity(g, precision)
    const archived = add(g, 'hedge_fund', 'discard')
    exercise(g.score(agenda(g, id)), d => {
      assert.equal(d.focus, design)
      return idx(d, archived)
    })
    assert.equal(archived.zone, 'hand')
  }
})

test('Ingatan with no excess leaves only the two meaningful choices when Salvo Testing also fires', () => {
  const g = fixture()
  const design = identity(g, precision)
  const salvo = scored(g, 'salvo_testing')
  const archived = add(g, 'hedge_fund', 'discard')
  const project = agenda(g, 'project_ingatan')
  let orders = 0
  exercise(g.score(project), d => {
    if (d.focus) return pick(d, archived, 'No')
    orders++
    assert.deepEqual(d.options.map(o => o.card).sort(), [design.uid, salvo.uid].sort())
    return idx(d, design)
  })
  assert.equal(orders, 1)
  assert.equal(archived.zone, 'hand')
  assert.equal(g.runner.core, 0)
})

test('Longevity Serum can supply a Precision Design target even when Archives starts empty', () => {
  const g = fixture()
  const design = identity(g, precision)
  const serum = agenda(g, 'longevity_serum')
  const operation = add(g, 'hedge_fund')
  assert.equal(g.corp.discard.length, 0)
  let recovered = false
  exercise(g.score(serum), d => {
    assert.ok(!d.options[0].trigger)
    if (d.focus === design) {
      assert.equal(operation.zone, 'discard')
      recovered = true
      return idx(d, operation)
    }
    if (d.options[0].pickPurpose === 'trash') {
      assert.equal(operation.zone, 'hand')
      if (!d.pickProgress?.picked.length) return idx(d, operation)
    }
    return d.options.findIndex(o => o.mode === 'decline')
  })
  assert.equal(recovered, true)
  assert.equal(operation.zone, 'hand')
})

test('Hybrid Release order cannot disclose whether a facedown Archives card is installable', () => {
  for (const id of ['hedge_fund', 'palisade']) {
    const g = fixture()
    const design = identity(g, precision)
    const archived = add(g, id, 'discard')
    const hybrid = agenda(g, 'hybrid_release')
    let orders = 0
    exercise(g.score(hybrid), d => {
      if (d.focus) return idx(d, archived)
      orders++
      assert.ok(idx(d, hybrid) >= 0)
      return idx(d, design)
    })
    assert.equal(orders, 1)
    assert.equal(archived.zone, 'hand')
  }
})

test('Identical Cyberdex payouts skip ordering but still offer Zwicky’s draw after the first payout', () => {
  for (const observer of ['none', 'ready', 'spent', 'manual']) {
    const g = fixture()
    if (observer !== 'none') identity(g, 'the_zwicky_group_invisible_hands')
    if (observer === 'spent') exercise(g.gainFrom(add(g, 'hedge_fund'), 9))
    const first = scored(g, 'cyberdex_sandbox')
    const second = scored(g, 'cyberdex_sandbox')
    if (observer === 'manual') g.manualWindows.corp = true
    const before = g.corp.credits
    const cards = g.corp.hand.length
    let orders = 0
    exercise(g.emit('purge'), d => {
      if (idx(d, first) >= 0) {
        orders++
        return idx(d, second)
      }
      assert.equal(g.corp.credits, before + 4)
      return pick(d, 'Yes')
    })
    assert.equal(orders, Number(observer === 'manual'))
    assert.equal(g.corp.credits, before + 8)
    assert.equal(g.corp.hand.length, cards + Number(observer === 'ready' || observer === 'manual'))
  }
})
