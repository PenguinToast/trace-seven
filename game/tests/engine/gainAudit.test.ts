import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { reopen } from './restore.ts'
import { corp, msg } from '../../engine/logMessages.ts'
import { firstHeist } from '../../heist/model.ts'
import type { Frame, ResourceChange } from '../../types.ts'
import { summarizeChanges } from '../../ui/table/changeSummary.ts'
import { checkCauses, checkOwners } from '../audit/receiptChecks.ts'
import { add, agenda, exercise, fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

// Rebuild the summary from each damaged ledger. Agreement between the
// summary and the ledger alone would accept all of these corruptions.
function verify(before: Frame, g: Match, test: (
  changes: ResourceChange[], check: (changes: ResourceChange[]) => void,
) => void) {
  for (const viewer of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const view = g.project(viewer)
    const previous = { ...before[viewer]!, side: view.side }
    const check = (resources: ResourceChange[]) => {
      const copy = { ...view, resources }
      checkOwners(viewer, copy, summarizeChanges(previous, copy).rows, previous)
    }
    check(view.resources!)
    test(view.resources!, check)
  }
}

test('Hedge Fund needs one gain on its own caption, separate from the play and its payment', () => {
  const g = fixture(true)
  const hedge = add(g, 'hedge_fund')
  start(g)
  const before = g.frame()
  step(g, 'play', hedge)
  verify(before, g, ([cost, gain], check) => {
    assert.deepEqual([cost.amount, gain.amount], [-5, 9])
    for (const owner of [cost.owner, 3, 'unannounced', 'payment'] as const)
      assert.throws(() => check([cost, { ...gain, owner }]), /pool change|Pool change/)
    assert.throws(() => check([cost]), /Missing pool change/)
    assert.throws(() => check([cost, gain, gain]), /Duplicate or reordered gain/)
    for (const patch of [{ amount: 4 }, { amount: -9 }, { sourceId: 'sure_gamble' }, { source: 'Sure Gamble' }])
      assert.throws(() => check([cost, { ...gain, ...patch }]), /Incorrect pool change/)
  })
})

test('A play needs a cause on each new caption and silent resolution, without rewriting older entries', () => {
  const g = fixture(true)
  const hedge = add(g, 'hedge_fund')
  start(g)
  const before = g.project('spectator')
  step(g, 'play', hedge)
  const view = g.project('spectator')
  const lines = view.logMessages!
  const events = view.events!
  const check = (logMessages = lines, changes = events) =>
    checkCauses({ ...view, logMessages, events: changes }, before)
  check(lines.with(0, { ...lines[0], cause: undefined }))
  const gain = lines.at(-1)!
  assert.throws(() => check(lines.with(-1, { ...gain, cause: undefined })), /Invalid display cause/)
  const leak = { kind: 'hidden' as const, uid: hedge.uid }
  assert.throws(() => check(lines.with(-1, { ...gain, cause: leak })), /Invalid display cause/)
  const self = { kind: 'entry' as const, at: view.logCount! }
  assert.throws(() => check(lines.with(-1, { ...gain, cause: self })), /Forward display cause/)
  assert.equal(events.at(-1)!.kind, 'resolve')
  assert.throws(() => check(lines, events.with(-1, { ...events.at(-1)!, cause: undefined })), /Missing or invalid cause/)
})

test('A loss and a gain from different cards retain their order across private log lines', () => {
  const g = fixture(true)
  const ice = live(g, 'palisade', 'hq')
  const program = install(g, 'makler')
  start(g)
  const before = g.frame()
  g.resources.reset()
  g.gain('runner', -2, ice)
  g.log(corp(msg('Card ability')), 'corp')
  g.gain('runner', 2, program)
  verify(before, g, ([loss, gain], check) => {
    assert.deepEqual([loss.amount, gain.amount], [-2, 2])
    assert.throws(() => check([gain]), /Missing pool change/)
    assert.throws(() => check([gain, loss]), /Duplicate or reordered gain/)
    assert.throws(() => check([{ ...loss, side: 'corp' }, gain]), /Incorrect pool change/)
    assert.throws(() => check([{ ...loss, source: gain.source }, gain]), /Incorrect pool change/)
  })
})

test('Campaign payouts require one matching reserve debit even if the card leaves play', () => {
  const g = fixture(true)
  live(g, 'nico_campaign').counters.credit = 3
  step(g, 'keep')
  const before = g.frame()
  step(g, 'keep')
  verify(before, g, ([debit, gain], check) => {
    assert.throws(() => check([gain]), /Incorrect held balance/)
    assert.throws(() => check([debit, debit, gain]), /Mismatched payout/)
    assert.throws(() => check([{ ...debit, owner: Number(gain.owner) + 1 }, gain]), /Orphaned withdrawal/)
    assert.throws(() => check([{ ...debit, bankUid: 'other' }, { ...gain, sourceUid: 'other' }]), /Incorrect held balance/)
    for (const patch of [{ amount: -2 }, { bankUid: 'other' }, { bank: 'Daily Casts' }, { owner: 'bank' }] as const)
      assert.throws(() => check([{ ...debit, ...patch }, gain]), /Mismatched payout|Orphaned withdrawal/)
  })
})

test('A scored agenda pays from its own reserve and keeps the balance when exchanged', () => {
  const g = fixture(true)
  const sales = agenda(g, 'corporate_sales_team')
  exercise(g.score(sales))
  assert.equal(sales.counters.credit, 10)
  step(g, 'keep')
  const before = g.frame()
  step(g, 'keep')
  verify(before, g, ([debit, gain], check) => {
    assert.deepEqual([debit.bankUid, gain.sourceUid, gain.amount], [sales.uid, sales.uid, 1])
    assert.throws(() => check([gain]), /Incorrect held balance/)
  })
  const paid = g.frame()
  g.resources.reset()
  g.move(sales, 'scored', 'runner')
  assert.equal(sales.counters.credit, 9)
  verify(paid, g, changes => assert.ok(!changes?.length))
})

test('Surveillance credits belong to the system even when the Runner ends the turn', () => {
  const heist = { ...firstHeist('docklands_pass', 2, 'surveillance', 'warehouse', 2), job: 'hq' } as const
  const g = new Match('rules', decks['starter-corp'], decks['starter-runner'], { heist, setup: {} }, undefined, true)
  start(g)
  while (g.active === 'corp') {
    const view = g.project(g.actingSeat)
    const action = view.actions.find(a => ['credit', 'end-turn', 'continue'].includes(a.kind)) ?? view.actions[0]
    g.apply(view.side, action.key)
  }
  while (g.runner.clicks) step(g, 'credit')
  const before = g.frame()
  step(g, 'end-turn')
  verify(before, g, ([reward], check) => {
    assert.deepEqual([reward.side, reward.amount, reward.source], ['corp', 2, 'Surveillance'])
    assert.throws(() => check([{ ...reward, source: 'End turn' }]), /Incorrect pool change/)
    assert.throws(() => check([]), /Missing pool change/)
  })
})

test('Two equal tag changes and bad publicity must keep their own announcements', () => {
  const g = fixture(true)
  start(g)
  const before = g.frame()
  g.resources.reset()
  exercise(g.tag(1))
  exercise(g.badPublicity(1))
  exercise(g.tag(1))
  verify(before, g, ([first, bad, last], check) => {
    assert.throws(() => check([last, bad, first]), /Misplaced tag/)
    assert.throws(() => check([first, { ...bad, owner: first.owner }, last]), /Misplaced tag/)
    assert.throws(() => check([first, last]), /Misplaced tag/)
  })
})

test('Cashing out a loaded Harvester clears the bank on trash before paying the pool', () => {
  const g = fixture(true)
  const bank = live(g, 'cybersand_harvester')
  bank.counters.credit = 3
  start(g)
  const before = g.frame()
  step(g, 'ability', bank)
  verify(before, g, ([clear, gain], check) => {
    assert.ok(Number(clear.owner) < Number(gain.owner))
    assert.throws(() => check([{ ...clear, owner: gain.owner }, gain]), /Misplaced bank clearance/)
    assert.throws(() => check([gain]), /Incorrect held balance/)
  })
})

test('A newly installed bank needs its entire load on the install even without a payout', () => {
  const g = fixture(true)
  g.active = 'runner'
  const contract = add(g, 'telework_contract')
  start(g)
  const before = g.frame()
  step(g, 'play', contract)
  verify(before, g, ([cost, load], check) => {
    assert.equal(load.amount, 9)
    assert.equal(load.bankUid, contract.uid)
    assert.throws(() => check([cost, { ...load, bankUid: undefined }]), /Missing public bank handle/)
    assert.throws(() => check([cost]), /Incorrect held balance/)
    assert.throws(() => check([cost, { ...load, amount: 8 }]), /Incorrect held balance/)
    for (const owner of [1, 'bank'] as const)
      assert.throws(() => check([cost, { ...load, owner }]), /load of Telework Contract/)
  })
})

test('Recurring credits refill the exact copies and animate their separate amounts', () => {
  const g = fixture(true)
  g.active = 'runner'
  const whizzard = identity(g, 'reboot_whizzard_master_gamer')
  const first = install(g, 'cezve'), second = install(g, 'cezve')
  first.counters.credit = 0
  second.counters.credit = 1
  step(g, 'keep')
  const before = g.frame()
  step(g, 'keep')
  verify(before, g, ([refill, full, partial], check) => {
    assert.equal(refill.bankUid, whizzard.uid)
    assert.equal(refill.amount, 3)
    assert.throws(() => check([full, partial]), /Incorrect held balance/)
    assert.equal(full.bankUid, first.uid)
    assert.equal(partial.bankUid, second.uid)
    assert.throws(() => check([refill, { ...full, bankUid: second.uid }, partial]), /Incorrect held balance/)
  })
  for (const seat of ['corp', 'runner'] as const) {
    const { targets } = summarizeChanges(before[seat], g.project(seat))
    assert.deepEqual(targets.find(t => t.uid === whizzard.uid)?.counters, [{ kind: 'recurringCredit', amount: 3 }])
    assert.deepEqual(targets.find(t => t.uid === first.uid)?.counters, [{ kind: 'recurringCredit', amount: 2 }])
    assert.deepEqual(targets.find(t => t.uid === second.uid)?.counters, [{ kind: 'recurringCredit', amount: 1 }])
  }
})

test('A facedown bank keeps its copy private when its balance clears', () => {
  const g = fixture(true)
  const bank = install(g, 'nico_campaign', 'new')
  bank.counters.credit = 3
  const uid = bank.uid, before = g.frame()
  g.resources.reset()
  exercise(g.trash(bank))
  verify(before, reopen(g), ([clear], check) => {
    assert.equal(clear.bankUid, undefined)
    if (!clear.sourceId) assert.throws(() => check([{ ...clear, bankUid: uid }]), /Private bank handle/)
  })
})

test('Side Hustle loads on install and shows the final run credit before its payout', () => {
  const g = fixture(true)
  g.active = 'runner'
  const hustle = add(g, 'side_hustle')
  start(g)
  const before = g.frame()
  step(g, 'play', hustle)
  verify(before, g, ([cost, load]) => assert.equal(load.owner, cost.owner))
  hustle.counters.credit = 5
  const installed = g.frame()
  step(g, 'run')
  verify(installed, g, ([load, gain, debit]) => {
    assert.equal(load.amount, 1)
    assert.ok(typeof load.owner === 'number' && load.owner < Number(gain.owner))
    assert.equal(gain.amount, 6)
    assert.equal(debit.owner, gain.owner)
  })
})
