import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, idx, live, run, start, step } from '../rulings/corpRulingsHelpers.ts'

test('La Costa and Vig can resolve in either order, including at zero advancement', () => {
  for (const installedFirst of ['ubiquitous_vig', 'la_costa_grid']) {
    for (const advanceFirst of [true, false]) {
      const g = fixture()
      const first = live(g, installedFirst)
      const vig = first.id === 'ubiquitous_vig' ? first : live(g, 'ubiquitous_vig', first.server)
      const grid = first === vig ? live(g, 'la_costa_grid', first.server) : first
      const before = g.corp.credits
      const picks: string[] = []
      exercise(g.emit('turnStart'), d => {
        const purpose = d.options[0].pickPurpose!
        picks.push(purpose)
        return idx(d, purpose === 'order' && advanceFirst ? grid : vig)
      })
      assert.deepEqual(picks, ['order', 'advance'])
      assert.equal(vig.counters.advancement, 1)
      assert.equal(g.corp.credits, before + Number(advanceFirst))
    }
  }
})

function payouts(withDraw = false) {
  const g = fixture(true)
  const vig = live(g, 'ubiquitous_vig')
  vig.counters.advancement = 1
  const grid = live(g, 'la_costa_grid', vig.server)
  live(g, 'refuge_campaign')
  live(g, 'nico_campaign')
  if (withDraw) live(g, 'csr_campaign')
  step(g, 'keep')
  step(g, 'keep')
  return { g, vig, grid, actions: () => g.project('corp').actions }
}

test('Collect leaves adjustable Vig income pending and older bulk selections still replay', () => {
  const { g, vig, grid, actions } = payouts()
  const before = g.corp.credits
  const income = actions().filter(a => a.triggerIncome)
  assert.deepEqual(income.map(a => a.triggerIncome), [2, 3])
  const keys = income.map(a => a.key)
  const move = g.record('corp', keys[0], { pickKeys: keys })
  const copy = payouts().g
  copy.resume('corp', move)
  assert.deepEqual(copy.frame(), g.frame())
  assert.equal(g.corp.credits, before + 5)
  assert.deepEqual(actions().map(a => a.card), [vig.uid, grid.uid])
  g.apply('corp', actions().find(a => a.card === grid.uid)!.key)
  g.apply('corp', actions().find(a => a.card === vig.uid)!.key)
  assert.equal(g.corp.credits, before + 7)

  // CSR also caused an order prompt before this change. That prompt let
  // the Corp explicitly include Vig in Collect at its original amount.
  const old = payouts(true)
  const actionsBefore = old.actions()
  const picks = old.g.menu().filter((_, i) => actionsBefore[i].triggerIncome || actionsBefore[i].card === old.vig.uid)
  old.g.resume('corp', { choice: picks[0], picks, route: [] })
  assert.equal(old.g.corp.credits, before + 6)
  assert.deepEqual(old.actions().map(a => a.id), ['la_costa_grid', 'csr_campaign'])
})

test('Collect checks which advancement effects can actually change this Vig', () => {
  for (const source of ['hearts_and_minds', 'cohort_guidance_program', 'la_costa_grid']) {
    const g = fixture()
    const vig = live(g, 'ubiquitous_vig')
    vig.counters.advancement = 2
    live(g, source) // A different server is out of La Costa's reach.
    live(g, 'refuge_campaign')
    live(g, 'clearinghouse')
    add(g, 'hedge_fund', 'discard')
    step(g, 'keep')
    step(g, 'keep')
    const quote = g.project('corp').actions.find(a => a.card === vig.uid)!
    assert.equal(quote.triggerIncome, source === 'la_costa_grid' ? 2 : undefined)
  }
})

test('Recorded automatic Vig payouts still precede the original La Costa target prompt', () => {
  function setup() {
    const g = fixture()
    const vig = live(g, 'ubiquitous_vig')
    live(g, 'la_costa_grid', vig.server)
    step(g, 'keep')
    return g
  }
  const g = setup(), old = setup()
  const move = g.record('runner', g.project('runner').actions.find(a => a.kind === 'keep')!.key)
  const i = g.project('corp').actions.findIndex(a => a.id === 'ubiquitous_vig')
  old.resume('runner', { ...move, route: [...move.route, ['order', g.menu()[i]]] })
  const advance = old.project('corp').actions.find(a => a.id === 'ubiquitous_vig')!
  assert.equal(advance.pickPurpose, 'advance')
  const credits = old.corp.credits
  old.record('corp', advance.key)
  assert.equal(old.corp.credits, credits)
})

test('Independent reveals or draws resolve with fixed income, but a draw changes the next reveal', () => {
  for (const reveal of [true, false]) {
    const g = fixture()
    const id = reveal ? 'public_health_portal' : 'anthill_excavation_contract'
    live(g, id)
    live(g, id)
    live(g, 'refuge_campaign')
    const { credits, hand: { length }, deck: [top] } = g.corp
    exercise(g.emit('turnStart'), d => assert.fail(d.prompt))
    assert.equal(g.corp.credits, credits + (reveal ? 6 : 10))
    assert.equal(g.corp.hand.length, length + (reveal ? 0 : 2))
    assert.equal(g.corp.deck[0] === top, reveal)
    assert.equal(!!g.flags.revealed, reveal)
  }
  for (const other of ['public_health_portal', 'empty deck', 'final payment', 'manual']) {
    const g = fixture()
    const anthill = live(g, 'anthill_excavation_contract')
    live(g, other === 'public_health_portal' ? other : 'refuge_campaign')
    if (other === 'empty deck') g.corp.deck.length = 0
    if (other === 'final payment') anthill.counters.credit = 4
    if (other === 'manual') g.manualWindows.corp = true
    const next = g.emit('turnStart').next()
    assert.ok(!next.done)
    assert.equal(next.value.options[0].pickPurpose, 'order', other)
  }
})

test('Only an entirely dormant Archives group skips order and every card still counts', () => {
  for (const ids of [['mavirus', 'esca'], ['mavirus', 'mavirus', 'mavirus']]) {
    const g = fixture()
    g.active = 'runner'
    g.runner.credits = 0
    const r = run(g)
    r.server = 'archives'
    for (const id of ids) add(g, id, 'discard')
    exercise(g.breach('archives'), d => assert.fail(d.prompt))
    assert.equal(r.accessed, ids.length)
  }
  for (const tagFirst of [true, false]) {
    const g = fixture()
    g.active = 'runner'
    g.runner.credits = 0
    run(g).server = 'archives'
    const esca = add(g, 'esca', 'discard')
    const trap = add(g, 'increased_drop_rates', 'discard')
    const grip = g.runner.hand.length
    exercise(g.breach('archives'), d => {
      if (d.options[0].pickPurpose === 'access') return idx(d, tagFirst ? trap : esca)
      assert.equal(d.focus, trap)
      return d.options.findIndex(a => a.answer)
    })
    assert.equal(g.runner.tags, 1)
    assert.equal(g.runner.hand.length, grip - Number(tagFirst))
  }
})

test('An older pending Archives order reopens while new automatic accesses replay by copy', () => {
  function approach() {
    const g = fixture(true)
    g.active = 'runner'
    g.runner.credits = 0
    add(g, 'mavirus', 'discard')
    add(g, 'esca', 'discard')
    start(g)
    g.record('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!.key)
    return g
  }
  const g = approach(), copy = approach(), old = approach()
  const move = g.record('runner', g.project('runner').actions.find(a => a.kind === 'continue')!.key)
  copy.resume('runner', move)
  assert.deepEqual(copy.frame(), g.frame())
  const index = move.route.findIndex(([site]) => site === 'order')
  assert.ok(index >= 0)
  old.resume('runner', { ...move, route: move.route.slice(0, index) })
  const options = old.project('runner').actions
  assert.deepEqual(options.map(a => a.id), ['esca', 'mavirus'])
  assert.ok(options.every(a => a.pickPurpose === 'access'))
  old.record('runner', options[1].key)
  assert.equal(old.project('runner').phase, 'action')
})
