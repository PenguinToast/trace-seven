import test from 'node:test'
import assert from 'node:assert/strict'
import { semanticIds } from '../../engine/choices.ts'
import { choiceValue, type Decision } from '../../engine/api.ts'
import { registry } from '../../registry.ts'
import { add, agenda, exercise, fixture, install, live, run, start, step } from '../rulings/corpRulingsHelpers.ts'

function identities(d: Decision) {
  const ids = semanticIds(d)
  const options = d.options.map((o) => ({ ...o, label: 'New wording' })).reverse()
  assert.deepEqual(semanticIds({ ...d, options, prompt: 'Other wording' }), ids.toReversed())
  return ids
}

test('Replaying No Free Lunch distinguishes removing a tag from gaining credits', () => {
  const g = fixture()
  const p = install(g, 'no_free_lunch')
  const menu = (): Decision => ({
    side: 'runner', phase: 'action',
    options: registry[p.id].abilities!(g, p, 'runner', 'action'),
  })
  const [gain] = identities(menu())
  g.runner.tags = 1
  const d = menu()
  const [gainAgain, untag] = identities(d)
  assert.equal(gainAgain, gain)
  assert.ok(untag && untag !== gain)
  // Missing rule identities must never cause a fallback to the visible text.
  const options = d.options.map(({ [choiceValue]: _, ...o }) => o)
  assert.throws(() => semanticIds({ ...d, options }), /Ambiguous/)
})

test('Brân’s identical end-the-run subroutines keep their identities after another subroutine breaks', () => {
  const g = fixture()
  const breaker = install(g, 'cleaver')
  const ice = live(g, 'bran_1_0', 'rd')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map((s) => ({ ...s, broken: false, fired: false, native: true }))
  let selected: string | undefined
  exercise(g.breakSubs(breaker, 2), (d) => {
    const ids = identities(d)
    if (!selected) {
      assert.equal(d.options[1].label, d.options[2].label)
      selected = ids[2]
      return 0
    }
    assert.equal(ids.indexOf(selected), 1)
    return ids.indexOf(selected)
  })
  assert.deepEqual(r.subs.map((s) => s.broken), [true, false, true])
})

test('Yakov’s simultaneous triggers name each trashed copy independently', () => {
  const g = fixture()
  const yakov = live(g, 'yakov_erikovich_avdakov')
  const ice = [install(g, 'palisade', yakov.server), install(g, 'palisade', yakov.server)]
  const balance = g.corp.credits
  let ordered = false
  exercise(g.trashMany(ice), (d) => {
    assert.equal(d.options.length, 2)
    assert.equal(d.options[0].label, d.options[1].label)
    identities(d)
    ordered = true
    return 1
  })
  assert.ok(ordered)
  assert.equal(g.corp.credits, balance + 4)
})

test('Vera selects the exact revealed copy even with a restored menu, without exposing grip UIDs', () => {
  const g = fixture()
  const vera = live(g, 'vera_ivanovna_shuyskaya')
  const scorer = agenda(g, 'offworld_office')
  const first = add(g, 'sure_gamble')
  const second = add(g, 'sure_gamble')
  start(g)
  step(g, 'score', scorer)
  step(g, 'choice', vera)
  step(g, 'choice') // Reveal the grip.
  const menu = g.menu()
  const chosen = menu[g.runner.hand.indexOf(second)]
  assert.ok(chosen)
  g.restoreMenu(menu.toReversed())
  const actions = g.project('corp').actions
  assert.ok(actions.every((a) => !a.card && !Object.getOwnPropertySymbols(a).length))
  assert.deepEqual(g.project('runner').actions, [])
  const input = g.record('corp', actions[g.menu().indexOf(chosen)].key)
  assert.ok('choice' in input && input.choice === chosen)
  assert.equal(second.zone, 'discard')
  assert.equal(first.zone, 'hand')
})
