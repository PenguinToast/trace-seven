import assert from 'node:assert/strict'
import test from 'node:test'
import { checkOwners } from '../audit/receiptChecks.ts'
import { reopen } from '../engine/restore.ts'
import { logWindow, newLogMessages } from '../../logEvents.ts'
import { cardAlias, msg } from '../../engine/messages.ts'
import { card, corp, gain, line } from '../../engine/logMessages.ts'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import type { View } from '../../types.ts'
import { cardPayouts, changeHistory, paymentReceipt, paymentTally, summarizeChanges, type ChangeStep } from '../../ui/table/changeSummary.ts'
import { breakCaptions, groupBreakLog, logRows } from '../../ui/table/breakLog.ts'
import { earlierReplaySteps, projectStep } from '../../ui/table/logHistory.ts'
import { clickCaptions, logReceipts, playCaptions, playWithGain } from '../../ui/table/logReceipts.ts'
import { pricedReceipt, quotedPayments } from '../../ui/table/logPrice.ts'
import { add, exercise, fixture, identity, idx, install, live, pass, pick, run, start, step } from '../rulings/corpRulingsHelpers.ts'

function receipts(view: View, previous?: View, mode: ChangeStep['mode'] = 'live', lines = logWindow(view)) {
  const { batch } = projectStep(previous, view, 1, mode)
  return logReceipts(lines, view.logCount, [{ ...batch, rows: logRows(batch) }])
}

function clickLines(previous: View, view: View) {
  const { batch, lines } = projectStep(previous, view, 1, 'history')
  const priced = clickCaptions([batch])
  const details = [...logReceipts(lines, view.logCount, [batch]).values()].flatMap(list => list.flatMap(r => r.rows))
  assert.ok(!details.some(r => r.label.includes(' click')), 'click cost repeated in expanded details')
  return lines.map((l, i) => priced(l, view.logCount! - lines.length + i + 1))
    .filter(l => l.clickCost || l.raw.includes(' click'))
    .map(l => l.clickCost ? [l.clickCost, l.raw] : l.raw)
}

test('A public install keeps its click through a replacement choice without revealing the card', () => {
  const g = fixture(true)
  install(g, 'whitespace', 'hq')
  const ice = add(g, 'ping')
  const opening = g.frame()
  start(g)
  const before = g.frame()
  g.apply('corp', before.corp.actions.find(a => a.card === ice.uid && a.server === 'hq')!.key)
  const paying = g.frame()
  g.apply('corp', paying.corp.actions.find(a => a.mode === 'decline')!.key)
  const after = g.frame()
  step(g, 'draw')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    assert.deepEqual(clickLines(opening[seat]!, before[seat]!), []) // mandatory draw
    assert.deepEqual(clickLines(before[seat]!, paying[seat]!), [])
    assert.deepEqual(clickLines(paying[seat]!, after[seat]!), [[1, 'Corp installs ice protecting HQ']])
    const draw = g.project(seat)
    assert.deepEqual(clickLines(after[seat]!, draw), [[1, 'corp draws 1 card']])
    assert.deepEqual(clickLines(after[seat]!, { ...draw, boardReceipts: undefined }), [])
  }
})

test('A refunded click and a run toll stay distinct from the original action', () => {
  const g = fixture(true)
  identity(g, 'nebula_talent_management_making_stars').marks.face = 1
  const hedge = add(g, 'hedge_fund')
  start(g)
  const before = g.project('spectator')
  step(g, 'play', hedge)
  const after = g.project('spectator')
  assert.equal(after.corp.clicks, before.corp.clicks)
  const refund = clickLines(before, after)
  assert.equal(refund.length, 2)
  assert.deepEqual(refund[0], [1, 'corp plays Hedge Fund'])
  assert.match(String(refund[1]), /gains 1 click/)

  const run = fixture(true)
  run.active = 'runner'
  live(run, 'cold_site_server', 'hq').counters.power = 2
  start(run)
  const entrance = run.project('spectator')
  run.apply('runner', run.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  assert.deepEqual(clickLines(entrance, run.project('spectator')),
    ['runner spends 2 clicks · Cold Site Server', [1, 'Runner runs HQ']])
})

test('A Double shows its whole cost and a variable-cost play waits for its public caption', () => {
  const g = fixture(true)
  add(g, 'nico_campaign', 'discard')
  const op = add(g, 'retirement_plan')
  start(g)
  const before = g.project('spectator')
  step(g, 'play', op)
  assert.deepEqual(clickLines(before, g.project('spectator')), [[2, 'corp plays Retirement Plan']])

  const paying = fixture(true)
  const variable = add(paying, 'ip_enforcement')
  paying.runner.tags = 2
  start(paying)
  const hidden = paying.project('spectator')
  step(paying, 'play', variable)
  const choice = paying.project('spectator')
  assert.deepEqual(clickLines(hidden, choice), [])
  assert.equal(JSON.stringify(choice).includes(variable.id), false)
  paying.apply('corp', paying.project('corp').actions[0].key)
  assert.deepEqual(clickLines(choice, paying.project('spectator')), [[1, 'corp plays IP Enforcement']])
})

test('Nico Campaign payouts stay on their own copies across trash, private draws and the mandatory draw', () => {
  const g = fixture(true)
  const campaigns = [live(g, 'nico_campaign'), live(g, 'nico_campaign')]
  campaigns[0].counters.credit = 3
  step(g, 'keep')
  const before = g.frame()
  step(g, 'keep')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const view = g.project(seat)
    const lines = logWindow(view)
    const payouts = lines.flatMap((m, i) => m.raw === 'corp gains 3 credits · Nico Campaign' ? [i + 1] : [])
    assert.equal(payouts.length, 2)
    assert.equal(lines.at(-1)?.raw, 'corp draws 1 card')
    for (const mode of ['live', 'replay', 'history'] as const) {
      const previous = mode === 'history' ? undefined : before[seat]
      const all = receipts(view, previous, mode)
      for (const [i, at] of payouts.entries()) {
        const [receipt] = all.get(at)!
        assert.equal(receipt.standalone, false)
        assert.deepEqual(receipt.rows.map(row => row.deltas.map(d => [d.bankUid, d.sourceUid, d.amount])),
          [[[campaigns[i].uid, undefined, -3], [undefined, campaigns[i].uid, 3]]])
      }
      const tail = receipts(view, previous, mode, lines.slice(-1))
      if (seat === 'corp' && previous) {
        assert.deepEqual(tail.get(1)?.[0].rows.map(row => row.faces?.[0].uid), [view.corp.hand.at(-1)?.uid])
      } else assert.equal(tail.size, 0)
    }
  }
})

test('The audit rejects swapped or combined ownership even for two identical campaign payouts', () => {
  const g = fixture(true)
  live(g, 'nico_campaign').counters.credit = 3
  live(g, 'nico_campaign')
  step(g, 'keep')
  const before = g.project('corp')
  step(g, 'keep')
  const view = g.project('corp')
  const owners = view.resources!.filter(d => d.kind === 'credits' && d.amount === 3).map(d => d.owner)
  assert.equal(owners.length, 2)
  const [a, b] = owners
  const verify = (v: View) => checkOwners('corp', v, summarizeChanges(before, v).rows)
  verify(view)
  for (const first of [a, b]) {
    const resources = view.resources!.map(d => ({
      ...d, owner: d.owner === a ? first : d.owner === b ? a : d.owner,
    }))
    assert.throws(() => verify({ ...view, resources }), /Duplicate or reordered gain/)
  }
})

test('Seeking preserves campaign payouts and private draw details only within their visible window', () => {
  const g = fixture(true)
  live(g, 'nico_campaign').counters.credit = 3
  step(g, 'keep')
  const before = g.frame()
  step(g, 'keep')
  const payout = g.frame()
  step(g, 'credit')
  const after = g.frame()
  for (const side of ['corp', 'runner', 'spectator'] as const) {
    const tape = [before[side]!, payout[side]!, after[side]!]
    const lines = logWindow(tape[2])
    const at = lines.findIndex(m => m.raw === 'corp gains 3 credits · Nico Campaign')
    assert.ok(at >= 0)
    const seek = (start: number) => {
      const tail = lines.slice(start)
      const history = earlierReplaySteps(tape, 2, tail.length)
      return logReceipts(tail, tape[2].logCount, history.map(b => ({ ...b, rows: logRows(b) })))
    }
    for (const start of [0, at]) {
      const visible = seek(start)
      assert.deepEqual(visible.get(at - start + 1)?.[0].rows[0].deltas.map(d => d.amount), [-3, 3])
      const faces = [...visible.values()].flat(2).flatMap(r => r.rows.flatMap(row => row.faces ?? []))
      if (side === 'corp') assert.ok(faces.some(face => face.uid === tape[1].corp.hand.at(-1)?.uid))
      else assert.deepEqual(faces, [])
    }
    assert.equal(seek(lines.length - 1).size, 0)
    assert.ok(earlierReplaySteps(tape, 1, lines.length).every(batch => batch.step < 1))
  }
})

test('A split payment stays on the payment line when a different effect follows', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'funhouse', 'rd')
  install(g, 'cezve')
  g.corp.badPub = 1
  start(g)
  const choose = (label: string) => g.apply('runner', g.project('runner').actions.find(a => a.label === label)!.key)
  choose('Run R&D')
  choose('Take 1 tag')
  step(g, 'continue')
  const before = g.frame()
  choose('Pay 4 credits')
  exercise(g.draw('runner', 1))
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const view = g.project(seat)
    const paid = view.log.findIndex(line => line.includes('pays 4 credits to avoid')) + 1
    const all = receipts(view, before[seat])
    const row = all.get(paid)![0].rows[0]
    assert.deepEqual(paymentReceipt(row)?.shares.map(s => [s.name, s.amount]), [['Run', 1], ['Cezve', 2], ['Pool', 1]])
    assert.deepEqual(quotedPayments([row], 'runner', 4, logWindow(view)[paid - 1].message), [row])
    assert.ok(paid < view.log.length)
    assert.equal(all.get(view.log.length)?.filter(r => !r.standalone)[0]?.rows.length, seat === 'runner' ? 1 : undefined)
  }
})

test('A discounted play counts the pool payment once and still shows the card moving to the heap', () => {
  const g = fixture(true)
  g.active = 'runner'
  const source = install(g, 'ghosttongue')
  const event = add(g, 'sure_gamble')
  start(g)
  const before = g.project('runner')
  step(g, 'play', event)
  const view = g.project('runner')
  const at = view.log.findIndex(l => l.includes('plays Sure Gamble')) + 1
  const receipt = receipts(view, before).get(at)![0]
  const price = receipt.rows.find(r => r.price)!.price!
  assert.equal(price.paid, 4)
  assert.deepEqual(price.tables[0].shares[0].source, card(source))
  const visible = pricedReceipt(receipt, logWindow(view)[at - 1].message).rows
  assert(visible.some(r => r.destination === 'discard'))
  assert(!visible.some(r => r.deltas.some(d => d.reason === 'paid')))
  assert(receipt.rows.some(r => r.deltas.some(d => d.amount === -4)), 'the ledger is unchanged')
})

test('Pool losses and emptied banks follow the matching source and the exact trashed copy', () => {
  const g = fixture(true)
  const campaign = live(g, 'nico_campaign')
  start(g)
  const before = g.frame()
  g.resources.reset()
  g.gain('runner', -1, campaign)
  exercise(g.trash(campaign))
  exercise(g.draw('corp', 1))
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const view = g.project(seat)
    const all = receipts(view, before[seat])
    const loss = view.log.findIndex(line => line === 'runner loses 1 credit · Nico Campaign') + 1
    const trash = view.log.findIndex(line => line === 'Trashed Nico Campaign') + 1
    assert.deepEqual(all.get(loss)?.[0].rows.map(r => [r.side, r.deltas[0].amount]), [['runner', -1]])
    assert.deepEqual(all.get(trash)?.[0].rows.map(r => [r.side, r.deltas[0].amount]), [['corp', -6]])
    assert.equal(all.get(view.log.length)?.length, seat === 'corp' ? 1 : undefined)
  }
})

test('Play costs and destinations stay with the play when the same card pays out', () => {
  const g = fixture(true)
  const card = add(g, 'hedge_fund')
  start(g)
  const before = g.frame()
  step(g, 'play', card)
  for (const seat of ['runner', 'corp', 'spectator'] as const) {
    const view = g.project(seat)
    const all = receipts(view, before[seat])
    const play = all.get(view.log.length - 1)![0].rows
    const gain = all.get(view.log.length)![0].rows
    assert.deepEqual(play.map(r => [r.destination, r.deltas.map(d => d.amount)]), [['discard', [-5]]])
    assert.deepEqual(gain.map(r => [r.destination, r.deltas.map(d => d.amount)]), [[undefined, [9]]])
    const playEvent = 'hedge_fund_event_id'
    const receipt = all.get(view.log.length - 1)![0]
    const payout = all.get(view.log.length)![0]
    const line = logWindow(view).at(-1)!
    const cost = { ...play[0].deltas[0], cause: { kind: 'event', event: playEvent } as const }
    const linked = { ...receipt, rows: [{ ...play[0], deltas: [cost] }] }
    const cause = { kind: 'card', id: card.id, playEvent } as const
    assert.deepEqual(playWithGain(linked, view.logCount! - 1, { ...line, cause }, payout)?.rows[0].deltas
      .map(d => d.amount), [-5, 9])
    assert.equal(playWithGain(linked, view.logCount! - 1, { ...line, cause: {
      ...cause, playEvent: 'different_play_id', playAt: view.logCount! - 1,
    } }, payout), undefined)
    const tail = receipts(view, before[seat], 'replay', logWindow(view).slice(-1))
    assert.deepEqual(tail.get(1)?.[0].rows, gain)
  }
})

test('Fully Operational annotates each viewer’s play only after the first effect and keeps both payouts separate', () => {
  const g = fixture(true)
  install(g, 'palisade', install(g, 'nico_campaign', 'new').server)
  const op = add(g, 'fully_operational')
  start(g)
  g.logSelection('corp', corp(card(op)))
  const frames = [g.frame()]
  step(g, 'play', op)
  frames.push(g.frame())
  for (let i = 0; i < 2; i++) {
    g.apply('corp', g.project('corp').actions.find(a => a.mode === 'gain-2-credits')!.key)
    frames.push(g.frame())
  }
  assert.notEqual(frames[1].corp.logCount, frames[1].runner.logCount)
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const views = frames.map(f => restoreView(JSON.parse(JSON.stringify(compactView(f[seat]!)))))
    const playAt = views[1].logCount!
    const history: ChangeStep[] = []
    for (let i = 1; i < views.length; i++) {
      const view = views[i], lines = logWindow(view).slice(playAt - view.logCount! - 1)
      history.unshift(projectStep(views[i - 1], view, i, 'replay').batch)
      const all = logReceipts(lines, view.logCount, history)
      const captions = playCaptions(lines, view.logCount, all)
      assert.equal(captions.size, i === 1 ? 0 : 2)
      if (i === 1) continue
      assert.equal(captions.get(playAt)?.raw, 'Corp plays Fully Operational · 1 repeat')
      assert.equal(captions.get(playAt + 2), null)
      const tail = lines.slice(1)
      assert.equal(playCaptions(tail, view.logCount, logReceipts(tail, view.logCount, history)).size, 0)
      if (i === 3) assert.deepEqual([1, 2, 4].map(at =>
        all.get(at)![0].rows.flatMap(row => row.deltas.map(d => d.amount))), [[-1], [2], [2]])
    }
  }
})

test('A granted play keeps its own repeat count alongside the granting operation', () => {
  const g = fixture()
  install(g, 'palisade', install(g, 'nico_campaign', 'new').server)
  const op = add(g, 'fully_operational')
  exercise(g.play(add(g, 'sudden_commandment')), d => pick(d, op, 'Decline'))
  const view = g.project('runner')
  const captions = playCaptions(logWindow(view), view.logCount, receipts(view))
  const play = view.events!.findLast(e => e.kind === 'play' && e.id === op.id)!
  assert.equal(captions.get(play.at)?.raw, 'Corp plays Fully Operational · Sudden Commandment · 1 repeat')

  // Extra context on the play does not change the note's recorded owner.
  const lines = [...logWindow(view)]
  const index = lines.length - 1 + play.at - view.logCount!
  lines[index] = corp(lines[index].message, msg('Archives'))
  assert.equal(playCaptions(lines, view.logCount, receipts(view)).get(play.at)?.raw,
    'Corp plays Fully Operational · Sudden Commandment · Archives · 1 repeat')
})

test('Tag removal and a refund stay separate, as do repeated gains from the same source', () => {
  const g = fixture(true)
  const card = install(g, 'valentina_ferreira_carvalho')
  g.runner.tags = 1
  g.active = 'runner'
  start(g)
  const before = g.project('corp')
  step(g, 'remove-tag')
  g.gain('runner', 2, card)
  const view = g.project('corp')
  const all = receipts(view, before)
  assert.deepEqual([...all].sort(([a], [b]) => a - b).map(([, groups]) =>
    groups.flatMap(group => group.rows.flatMap(row => row.deltas.map(d => [d.kind, d.amount])))),
    [[['credits', -2], ['tags', -1]], [['credits', 1]], [['credits', 2]]])
})

test('Combined run taxes and private access payments match the caption received by each seat', () => {
  const g = fixture(true)
  identity(g, 'earth_station_sea_headquarters')
  live(g, 'reduced_service', 'hq').counters.power = 1
  g.active = 'runner'
  start(g)
  const before = g.project('runner')
  g.apply('runner', before.actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const after = g.project('runner')
  const tax = receipts(after, before).get(after.log.length - 1)![0]
  assert.deepEqual(tax.rows.map(r => [r.label, r.deltas[0].amount]), [['Earth Station: SEA Headquarters + Reduced Service', -3]])

  const game = fixture(true)
  const agenda = add(game, 'bellona', 'deck')
  game.active = 'runner'
  run(game).credits = 1
  const initial = game.frame()
  exercise(game.access(agenda), d => d.side === 'runner' ? idx(d, /^Steal/) : pass(d))
  for (const seat of ['runner', 'corp', 'spectator'] as const) {
    const view = game.project(seat)
    const at = view.log.findIndex(line => line.includes('pays 5 credits')) + 1
    assert.equal(view.log[at - 1].includes('Bellona'), seat === 'runner')
    const payment = receipts(view, initial[seat]).get(at)![0]
    assert.equal(payment.standalone, false)
    assert.deepEqual(payment.rows[0].deltas.map(d => d.amount), [-1, -4])
  }
})

test('Secret installs and public rez costs stay on their own lines before later draws', () => {
  const g = fixture(true)
  install(g, 'whitespace', 'rd')
  const ice = add(g, 'ping', 'discard')
  ice.faceup = true
  const before = g.frame()
  exercise(g.install(ice, 'rd'), pass)
  exercise(g.draw('corp', 1))
  const installed = g.frame()
  for (const seat of ['runner', 'corp', 'spectator'] as const) {
    const view = installed[seat]!
    const all = receipts(view, before[seat])
    const cost = all.get(view.log.length - 1)![0]
    assert.deepEqual(cost.rows[0].deltas.map(d => d.amount), [-1])
    assert.equal(JSON.stringify(cost).includes('Ping'), seat === 'corp')
    assert.equal(all.get(view.log.length)?.length, seat === 'corp' ? 1 : undefined)
  }
  g.resources.reset()
  exercise(g.rez(ice))
  exercise(g.draw('corp', 1))
  const after = g.project('runner')
  const all = receipts(after, installed.runner)
  const at = after.log.findIndex(line => line.includes('rezzes Ping')) + 1
  assert.deepEqual(all.get(at)?.[0].rows.map(r => r.label), ['Ping'])
  assert.equal(all.size, 1)
})

test('A cascade follows its last fired instruction, even when its final gain is the only line still visible', () => {
  const g = fixture(true)
  live(g, 'tithe', 'rd')
  g.active = 'runner'
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  const before = g.project('runner')
  step(g, 'continue')
  const view = g.project('runner')
  const all = receipts(view, before)
  assert.equal(all.get(view.log.length - 1)?.[0].cascades?.[0].ice.id, 'tithe')
  const tail = receipts(view, before, 'replay', logWindow(view).slice(-1))
  assert.deepEqual(tail.get(1), all.get(view.log.length))
  assert.equal(tail.get(1)?.[0].cascades, undefined)

  const verify = (v: View) => checkOwners('runner', v, summarizeChanges(before, v).rows)
  verify(view)
  assert.throws(() => verify({ ...view, logMessages: undefined }), /Missing structured log/)
  assert.throws(() => verify({ ...view, logCount: undefined }), /Invalid log count/)
  const cascades = view.cascades!.map(c => ({ ...c, owner: 'legacy' as const }))
  assert.throws(() => verify({ ...view, cascades }), /Missing ice instruction owner/)
})

test('Identical instructions on different ice own distinct receipts after a private selection', () => {
  const g = fixture(true)
  const copies = [live(g, 'tithe', 'rd'), live(g, 'tithe', 'hq')]
  run(g)
  const seats = ['corp', 'runner', 'omni', 'spectator'] as const
  const before = seats.map(seat => g.project(seat))
  g.logSelection('corp', corp(card(g.corp.hand[0])))
  for (const ice of copies) exercise(g.fireSub(ice, g.subs(ice)[1]))
  for (const [i, seat] of seats.entries()) {
    const view = g.project(seat)
    const start = before[i].logCount! + (seat === 'corp' || seat === 'omni' ? 1 : 0)
    assert.deepEqual(view.cascades?.map(c => c.owner), [start + 1, start + 3])
    assert.deepEqual(view.logMessages!.slice(-4).map(line => line.cause), copies.flatMap((ice, j) => [
      { kind: 'card', id: ice.id, uid: ice.uid },
      { kind: 'entry', at: start + 2 * j + 1 },
    ]))
    assert.ok(view.cascades?.every(c => !('owners' in c)))
    for (const mode of ['live', 'history', 'replay'] as const) {
      const all = receipts(view, mode === 'history' ? undefined : before[i], mode)
      for (const [j, ice] of copies.entries()) {
        const entry = all.get(start + 2 * j + 1)
        assert.deepEqual(entry?.flatMap(r => r.cascades?.map(c => c.ice.uid) ?? []), [ice.uid])
      }
    }
  }
})

test('Manual boost and bank-only payments remain attached before choosing the subroutine', () => {
  const g = fixture(true)
  g.active = 'runner'
  const card = add(g, 'overclock')
  live(g, 'karuna', 'hq')
  install(g, 'bukhgalter')
  start(g)
  step(g, 'play', card)
  const choose = (label: string) => g.apply('runner', g.project('runner').actions.find(a => a.label.startsWith(label))!.key)
  choose('HQ')
  for (const label of ['+1 strength', '+1 strength', 'Break 1']) {
    const before = g.project('runner')
    choose(label)
    const after = g.project('runner')
    const all = receipts(after, before)
    const parts = all.get(after.log.length)!
    assert.deepEqual(parts.map(p => p.standalone), [false])
    assert.deepEqual(parts[0].rows.flatMap(r => r.deltas.map(d => [d.bank, d.amount])), [['Overclock', -1]])
  }
})

test('Interleaved break payments keep equal totals with their own funding, even across reactions', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'ansel_1_0', 'hq')
  for (const id of ['echelon', 'cleaver', 'marjanah', 'trickster_taka', 'keiko', 'the_twinning']) install(g, id)
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.project('runner')
  g.apply('runner', before.actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  const payment = g.project('runner')
  assert.ok(payment.funding)
  g.apply('runner', payment.actions.find(a => a.mode === 1)!.key)
  const view = g.project('runner')
  assert.deepEqual(groupBreakLog(before, view, newLogMessages(before, view), summarizeChanges(before, view).rows), [])
  const all = receipts(view, before)
  const boost = view.log.findIndex(s => s.includes('for +2 strength · Echelon')) + 1
  const deltas = (n: number) => all.get(n)?.flatMap(r => r.rows.flatMap(row => row.deltas.map(d => [d.bank, d.amount])))
  assert.deepEqual(deltas(boost), [['Trickster Taka', -1], [undefined, -2]])
  assert.deepEqual(deltas(boost + 1), [[undefined, 1]])
  assert.deepEqual(deltas(view.log.length), [[undefined, -3]])
  assert.equal(all.get(view.log.length)?.[0].rows[0].label, 'Echelon · Total paid')
  assert.equal(all.size, 3)
})

test('A silent break cannot reuse a prior boost on join. The final manual break leaves a separate refund', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'hq')
  install(g, 'bukhgalter')
  start(g)
  const choose = (label: string) => g.apply('runner', g.project('runner').actions.find(a => a.label.startsWith(label))!.key)
  choose('Run HQ')
  choose('+1 strength')
  choose('+1 strength')
  const boost = g.project('runner')
  choose('Break 1')
  const choosing = g.project('runner')
  assert.equal(choosing.logCount, boost.logCount)
  assert.equal(receipts(choosing, undefined, 'history').get(choosing.log.length)?.[0].standalone, true)
  choose('↳ ')
  const before = g.project('runner')
  choose('Break 1')
  const view = g.project('runner')
  const all = receipts(view, before)
  assert.equal(view.log.at(-1), 'runner gains 2 credits · Bukhgalter')
  assert.deepEqual(all.get(view.log.length - 1)?.[0].rows.flatMap(row => row.deltas.map(d => d.amount)), [-1])
  // The encounter boost expired. Its loss has no action owner and must
  // stay separate from the break and the card's refund.
  const end = all.get(view.log.length)!
  assert.ok(end.every(r => r.standalone))
  assert.deepEqual(end.flatMap(r => r.rows.map(row => row.label)), ['Bukhgalter · −2 strength'])
})

test('A hidden source keeps the amount in the receipt without disclosing its identity', () => {
  const g = fixture(true)
  const hidden = install(g, 'regolith_mining_license', 'new')
  const at = g.effect('board', corp(msg('Card ability')))
  g.gain('corp', 2, hidden, { at })
  const view = g.project('runner')
  const receipt = receipts(view).get(view.log.length)
  assert.deepEqual(receipt?.[0].rows.flatMap(r => r.deltas.map(d => d.amount)), [2])
  assert.ok(!JSON.stringify(receipt).includes(hidden.card.title))
  assert.equal(view.resources?.at(-1)?.sourceId, undefined)
})

test('An identical gain by the same breaker keeps its detail after the refund, even in a clipped window', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'hq')
  const breaker = install(g, 'bukhgalter')
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.project('runner')
  g.apply('runner', before.actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  const restored = reopen(g).project('runner')
  assert.equal(restored.resources?.at(-1)?.activation, 'refund')
  assert.equal(receipts(restored).get(restored.log.length), undefined)
  g.gain('runner', 2, breaker)
  const view = g.project('runner')
  const end = view.logCount!
  const lines = logWindow(view).slice(-2)
  const { action, ...refund } = lines[0]
  assert.ok(action?.kind === 'ability' && action.uid === breaker.uid)
  assert.deepEqual(refund, lines[1])
  // The break event itself can be outside this window. Only the marked
  // refund can omit a duplicate detail, even with identical captions.
  const clipped = { ...view, log: view.log.slice(-2), logMessages: lines, events: [] }
  const visible = receipts(clipped)
  assert.deepEqual([...visible.keys()], [2])
  assert.deepEqual(visible.get(2)?.[0].rows.flatMap(r => r.deltas.map(d => d.amount)), [2])
  const legacy = { ...clipped, resources: view.resources!.map(d => ({ ...d, activation: undefined })) }
  assert.deepEqual([...receipts(legacy).keys()], [1, 2])
  const rows = summarizeChanges(before, view).rows
  checkOwners('runner', view, rows)
  const resources = view.resources!.map(d => d.reason === 'paid' ? { ...d, owner: 'legacy' as const } : d)
  const unlinked = { ...view, resources }
  assert.throws(() => checkOwners('runner', unlinked, summarizeChanges(before, unlinked).rows), /Unclassified resource change/)
  const hidden = rows.map(r => r.logAt === end ? { ...r, captioned: true } : r)
  assert.throws(() => checkOwners('runner', view, hidden), /without its full break/)

  for (const [amount, source] of [[1, 'Bukhgalter'], [2, 'Makler']] as const) {
    const wrong = line('runner', 'economy', gain('runner', amount), cardAlias(source))
    const changed = { ...view, logMessages: logWindow(view).with(-2, wrong), log: view.log.with(-2, wrong.raw) }
    assert.deepEqual(receipts(changed).get(view.log.length - 1)?.[0].rows[0].deltas.map(d => d.amount), [2])
    assert.throws(() => checkOwners('runner', changed, rows), /Incorrect pool change|Wrong refund source/)
  }
})

test('Run expiry and the exact event leaving play belong to jack out, without guessing from nearby gains', () => {
  const g = fixture(true)
  g.active = 'runner'
  const event = add(g, 'overclock')
  live(g, 'palisade', 'hq')
  install(g, 'cleaver')
  start(g)
  step(g, 'play', event)
  g.apply('runner', g.project('runner').actions.find(a => a.label === 'HQ')!.key)
  g.apply('runner', g.project('runner').actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  const before = g.project('runner')
  step(g, 'jack-out')
  const view = g.project('runner')
  const all = receipts(view, before)
  const result = all.get(view.log.length)!
  assert.deepEqual(result.map(r => r.standalone), [false])
  assert.deepEqual(result[0].rows.flatMap(r => r.deltas.map(d => [d.reason, d.amount])), [['expired', -4]])
  assert.deepEqual(result[0].rows.filter(r => r.destination).map(r => r.label), ['Overclock'])
})

test('A full break owns its gross costs and the first-break gain stays visible after it', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'hq')
  install(g, 'bukhgalter')
  install(g, 'cezve')
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.frame()
  g.apply('runner', before.runner.actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  const after = g.frame()
  step(g, 'jack-out')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const previous = before[seat]!, view = after[seat]!
    const lines = newLogMessages(previous, view)
    const rows = summarizeChanges(previous, view).rows
    assert.equal(view.runner.credits, previous.runner.credits)
    assert.deepEqual(paymentTally(rows), {
      side: 'runner', shares: [{ name: 'Cezve', message: cardAlias('Cezve'), amount: 2, recurringCredit: true }, { name: 'Pool', message: msg('Pool'), amount: 2 }],
    })
    const { gains, deposits } = cardPayouts(rows)
    assert.deepEqual(gains.map(d => d.amount), [2])
    assert.deepEqual(deposits, [])
    const breaks = groupBreakLog(previous, view, lines, rows)
    assert.equal(breaks.length, 1)
    const [group] = breaks
    assert.equal(group.caption.raw, 'Bukhgalter fully breaks Karunā · 4₡')
    assert.deepEqual(group.original, lines.slice(0, -1))
    assert.equal(lines.at(-1)?.raw, 'runner gains 2 credits · Bukhgalter')
    assert.equal(breakCaptions(breaks).has(view.logCount!), false)
    assert.deepEqual(group.details.map(row => row.label), ['Strength 1 → 3 · 2₡', 'Break #1, #2 · 2₡', 'Bukhgalter'])
    assert.deepEqual(group.details.flatMap(row => row.deltas.map(d => [d.bank, d.amount])), [['Cezve', -2], [undefined, -2]])
    const tail = receipts(view, previous, 'live', lines.slice(-2))
    assert.deepEqual([...tail.keys()], [1])
    assert.deepEqual(tail.get(1)?.[0].rows, group.details)
    assert.equal(receipts(view, previous, 'live', lines.slice(-1)).size, 0)
    const tape = [previous, view, g.project(seat)]
    assert.equal(earlierReplaySteps(tape, 2, 12)[0]?.breaks?.[0].caption.raw, group.caption.raw)
    assert.ok(earlierReplaySteps(tape, 1, 12).every(b => !b.breaks?.length))
    const batch: ChangeStep = { step: 1, mode: 'live', turn: view.turn, logCount: view.logCount, newLines: lines.length, rows, breaks }
    let history = [batch]
    for (let step = 2; step <= 22; step++) history = changeHistory(history, { ...batch, step, breaks: [] })
    assert.equal(history.at(-1), batch)
    assert.deepEqual(logRows(history.at(-1)!).slice(-group.details.length), group.details)
    assert.deepEqual(groupBreakLog(previous, view, lines.slice(1), rows), [])
    assert.deepEqual(groupBreakLog(previous, view, lines, summarizeChanges(previous, { ...view, resources: [] }).rows), [])
  }
})

test('Loading a bank and withdrawing from it in one decision keeps each side of the transfer together', () => {
  for (const id of ['anthill_excavation_contract', 'pennyshaver']) {
    const g = fixture(true)
    const corp = id === 'anthill_excavation_contract'
    g.active = corp ? 'corp' : 'runner'
    const card = install(g, id, corp ? 'new' : undefined)
    if (corp) {
      step(g, 'keep')
      step(g, 'keep')
    } else {
      start(g)
      card.counters.credit = 2
    }
    const before = g.frame()
    step(g, corp ? 'rez' : 'ability', card)
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      const view = g.project(seat)
      const all = receipts(view, before[seat])
      const first = before[seat]!.log.length + 1
      const deltas = (at: number) => all.get(at)?.flatMap(group => group.rows.flatMap(r => r.deltas.map(d => d.amount)))
      assert.deepEqual(deltas(first), corp ? [-3, 8] : [1])
      assert.deepEqual(deltas(first + 1), corp ? [4, -4] : [-3, 3])
      assert.ok([...all.values()].flat().every(group => !group.standalone))
    }
  }
})

test('A paused operation can finish on a named effect without moving the destination to a later draw', () => {
  const g = fixture(true)
  const card = add(g, 'predictive_planogram')
  start(g)
  step(g, 'play', card)
  const before = g.frame()
  step(g, 'choice')
  const view = g.project('runner')
  const parts = receipts(view, before.runner).get(view.log.length)!
  assert.equal(view.log.at(-1), 'corp gains 3 credits · Predictive Planogram')
  assert.deepEqual(parts.map(p => p.standalone), [false])
  assert.deepEqual(parts[0].rows.map(row => row.destination), [undefined, 'discard'])
})
