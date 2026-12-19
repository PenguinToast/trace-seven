import assert from 'node:assert/strict'
import test from 'node:test'
import { checkPaymentClaims, checkPayments } from '../audit/paymentAudit.ts'
import { reopen } from './restore.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

test('A priced play or install requires its own debit, even if it immediately pays out or loads credits', () => {
  for (const id of ['sure_gamble', 'telework_contract']) {
    const g = fixture(true)
    g.active = 'runner'
    const piece = add(g, id)
    start(g)
    const before = g.project('runner')
    const action = before.actions.find(a => a.kind === 'play' && a.card === piece.uid)!
    g.apply('runner', action.key)
    const view = g.project('runner')
    checkPayments(before, view, action)
    const [cost, effect] = view.resources!
    if (cost.amount < -1) {
      const split = [{ ...cost, amount: -1 }, { ...cost, amount: cost.amount + 1 }, effect]
      assert.throws(() => checkPayments(before, { ...view, resources: split }, action), /Duplicated funding/)
    }
    for (const resources of [[effect], [cost, cost, effect], [{ ...cost, owner: 1 }, effect], [{ ...cost, sourceId: 'other' }, effect]])
      assert.throws(() => checkPayments(before, { ...view, resources }, action), /Wrong total|Wrong payment source/)
  }
})

test('Equal-price boosts and breaks cannot swap owners, combine or attach to a refund', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'rd')
  install(g, 'bukhgalter')
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  const before = g.project('runner')
  const action = before.actions.find(a => a.dynamic === 'auto-pump-and-break')!
  g.apply('runner', action.key)
  const view = g.project('runner')
  checkPayments(before, view, action)
  const [a, b, c, d, refund] = view.resources!
  for (const resources of [[b, a, c, d, refund], [a, b, d, c, refund], [a, a, c, d, refund],
    [a, b, c, { ...d, owner: refund.owner }, refund]])
    assert.throws(() => checkPayments(before, { ...view, resources }, action), /Reordered payment|Wrong total/)
})

test('A manual break can pay before target selection but cannot detach its debit when it resolves immediately', () => {
  let g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'hq')
  install(g, 'bukhgalter')
  start(g)
  function choose(label: string) {
    const before = g.project('runner')
    const action = before.actions.find(a => a.label.startsWith(label))!
    g.apply('runner', action.key)
    const view = g.project('runner')
    checkPayments(before, view, action)
    return { before, view, action }
  }
  choose('Run HQ')
  choose('+1 strength')
  choose('+1 strength')
  const pending = choose('Break 1').view.resources![0]
  assert.equal(pending.owner, 'payment')
  assert.deepEqual(pending.cause, { kind: 'card', id: 'bukhgalter', uid: g.rig[0].uid })
  g = reopen(g)
  assert.deepEqual(g.project('runner').resources![0], pending)
  const resolved = choose('↳ ').view.events!.findLast(e => e.kind === 'run' && e.break)
  assert.ok(pending.action && resolved)
  assert.deepEqual(resolved.action, pending.action)
  const { before, view, action } = choose('Break 1')
  const [paid, refund] = view.resources!
  assert.notEqual(paid.action!.key, pending.action.key)
  assert.throws(() => checkPayments(before, { ...view, resources: [{ ...paid, owner: 'payment' }, refund] }, action), /Wrong total/)
})

test('Both psi bids attach to the reveal, while the Corp pays for a trace before the Runner bids', () => {
  for (const kind of ['psi', 'trace']) {
    const g = fixture(true)
    if (kind === 'psi') {
      g.active = 'runner'
      live(g, 'adrian_seis', 'hq')
      start(g)
      g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
      step(g, 'continue')
    } else {
      install(g, 'simulchip')
      const op = add(g, 'scapenet')
      start(g)
      g.flags.lastSuccess = 1
      step(g, 'credit')
      step(g, 'play', op)
    }
    for (const side of ['corp', 'runner'] as const) {
      const before = g.project(side)
      g.apply(side, before.actions.find(a => a.mode === 1)!.key)
      const view = g.project(side)
      checkPayments(before, view)
      if (side !== 'runner') continue
      for (const paid of view.resources!) {
        const resources = view.resources!.map(d => d === paid ? { ...d, owner: 'payment' as const } : d)
        assert.throws(() => checkPayments(before, { ...view, resources }), /Wrong total/)
      }
    }
  }
})

test('The payment audit checks every split account independently of the quoted total', () => {
  const g = fixture(true)
  live(g, 'funhouse', 'rd')
  install(g, 'cezve')
  g.active = 'runner'
  g.corp.badPub = 1
  start(g)
  const choose = (label: string) => g.apply('runner', g.project('runner').actions.find(a => a.label === label)!.key)
  choose('Run R&D')
  choose('Take 1 tag')
  step(g, 'continue')
  const before = g.project('spectator')
  choose('Pay 4 credits')
  const view = g.project('spectator')
  checkPayments(before, view)
  const [run, bank, pool] = view.resources!
  for (const resources of [[{ ...run, amount: -2 }, { ...bank, amount: -1 }, pool], [run, { ...bank, bank: 'Other' }, pool]])
    assert.throws(() => checkPayments(before, { ...view, resources }), /Wrong accounts/)
})

test('An included payment cannot silently become standalone when the resolving rule omits its claim', () => {
  const g = fixture()
  g.active = 'runner'
  g.runner.tags = 1
  start(g)
  g.claimPayment = () => {}
  assert.throws(() => {
    step(g, 'remove-tag')
    checkPaymentClaims(g)
  }, /unclaimed payment/)
})
