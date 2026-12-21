import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { target, mode, decline, choose, answer, finish, begin, branch, withCorpCard, use, start } from './roots.ts'

for (const [id, n, gain] of [
  ['grndl_refinery', 3, 12], ['ngo_front', 1, 5], ['ngo_front', 2, 8], ['thomas_haas', 3, 6],
  ['charlotte_cacador', 1, 3], ['reversed_accounts', 2, 0], ['cybersand_harvester', 2, 2],
  ['chief_slee', 5, 0], ['prana_condenser', 2, 0], ['drago_ivanov', 2, 0], ['false_flag', 7, 0], ['gene_splicer', 3, 0],
] as const) test(id + ' spends ' + n + ' counters for its printed benefit', () => {
  const g = fixture(true), root = live(g, id)
  g.runner.credits = 10
  const counter = id === 'cybersand_harvester' ? 'credit' :
    ['chief_slee', 'prana_condenser'].includes(id) ? 'power' : 'advancement'
  root.counters[counter] = n
  begin(g)
  if (id === 'charlotte_cacador') answer(g, root, decline)
  finish(g)
  use(g, root, id === 'ngo_front' ? new RegExp(String(gain)) : /./)
  finish(g)
  assert.equal(g.corp.credits, 5 + gain)
  if (id === 'chief_slee') assert.deepEqual([root.counters.power, g.runner.hand.length], [0, 0])
  else if (id === 'drago_ivanov') assert.deepEqual([root.counters.advancement, g.runner.tags], [0, 1])
  else if (id === 'false_flag' || id === 'gene_splicer') assert.equal(g.corp.points, id === 'false_flag' ? 3 : 1)
  else assert.equal(root.zone, 'discard')
  if (id === 'prana_condenser') assert.equal(g.runner.hand.length, 3)
  if (id === 'reversed_accounts') assert.equal(g.runner.credits, 2)
})

test('MCA can build the third power counter and immediately trade the three for clicks', () => {
  const g = fixture(true), root = live(g, 'mca_austerity_policy')
  root.counters.power = 2
  start(g)
  use(g, root)
  assert.deepEqual([g.corp.clicks, root.counters.power], [2, 3])
  use(g, root)
  finish(g)
  assert.deepEqual([root.zone, g.corp.clicks], ['discard', 5])
})

test('Marked Accounts pays from the reserve before the Corp adds three more credits', () => {
  const g = fixture(true), root = live(g, 'marked_accounts')
  root.counters.credit = 2
  begin(g)
  use(g, root)
  finish(g)
  assert.deepEqual([root.counters.credit, g.corp.credits, g.corp.clicks], [4, 6, 2])
})

test('Shell Corporation must choose between deposit and withdrawal', () => {
  for (const take of [true, false]) {
    const g = fixture(true), root = live(g, 'shell_corporation')
    root.counters.credit = 3
    start(g)
    use(g, root, take ? /take/i : /place/i)
    finish(g)
    assert.deepEqual([root.counters.credit, g.corp.credits], take ? [0, 8] : [6, 5])
    assert.ok(!actions(g).some(a => a.kind === 'ability' && a.card === root.uid))
  }
})

test('Sealed Vault can return fewer credits than hosted when it trashes itself', () => {
  const g = fixture(true), root = live(g, 'sealed_vault')
  root.counters.credit = 7
  start(g)
  use(g, root, /trash/i)
  choose(g, mode(2))
  finish(g)
  assert.deepEqual([root.zone, g.corp.credits, g.corp.clicks], ['discard', 7, 3])
})

test('C.I. Fund can reach six before checking its interest threshold', () => {
  const g = fixture(true), root = live(g, 'c_i_fund')
  root.counters.credit = 3
  begin(g)
  assert.deepEqual(actions(g).map(a => a.trigger).sort(), ['fundDeposit', 'fundInterest'])
  choose(g, a => a.card === root.uid && a.trigger === 'fundDeposit')
  answer(g, root, mode(3))
  finish(g)
  assert.deepEqual([g.corp.credits, root.counters.credit], [2, 8])
})

test('The Corp can expend Angélique Garza Correa from HQ when threat three is met', () => {
  const g = fixture(true), root = add(g, 'angelique_garza_correa')
  g.move(add(g, 'priority_requisition'), 'scored')
  start(g)
  choose(g, a => a.card === root.uid && /expend/i.test(a.label))
  finish(g)
  assert.deepEqual([root.zone, g.corp.credits, g.corp.clicks, g.runner.hand.length], ['discard', 4, 2, 4])
})

test('Contract Killer can choose damage over trashing the connection', () => {
  const g = fixture(true), root = live(g, 'contract_killer'), friend = install(g, 'kati_jones')
  root.counters.advancement = 2
  start(g)
  use(g, root)
  branch(g, root, 'damage')
  finish(g)
  assert.deepEqual([root.zone, friend.zone, g.runner.hand.length], ['discard', 'installed', 3])
})

test('Wage Workers grants a click for the third credit but not the fourth', () => {
  const g = withCorpCard('wage_workers')
  live(g, 'wage_workers')
  start(g)
  for (const remaining of [2, 1, 1, 0]) {
    choose(g, a => a.kind === 'credit')
    assert.equal(g.corp.clicks, remaining)
  }
  assert.equal(g.corp.credits, 9)
})

test('Historical playback keeps the recorded combined action menu after playing an operation', () => {
  const g = fixture(true), root = live(g, 'bioroid_work_crew'), op = add(g, 'hedge_fund')
  g.timingVersion = 10
  start(g)
  choose(g, target(op))
  assert.ok(!actions(g).some(target(root)))
  choose(g, a => a.kind === 'credit')
  assert.deepEqual([g.corp.clicks, g.corp.credits], [1, 10])
})
