// Run against real consecutive decisions. Rule fixtures may edit balances
// directly or skip projections, so only this pass requires complete ledgers.
import { isMainThread, parentPort, Worker, workerData } from 'node:worker_threads'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { worlds2026 } from '../../bench/worlds2026.ts'
import { Match } from '../../engine.ts'
import { eventNumber, eventRef } from '../../engine/eventWindow.ts'
import { validCardAction } from '../../engine/effectCause.ts'
import { canPair, library } from '../../lists.ts'
import { boardEvents, logWindow } from '../../logEvents.ts'
import { policyRoll } from '../../policyRoll.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { fixture, install, start } from '../rulings/corpRulingsHelpers.ts'
import { move, start as startPuzzle } from '../puzzles/play.ts'
import type { BoardDetail, BoardReceipt, BoardEvent, CardAction, EffectCause, EventRef, ResourceChange, View } from '../../types.ts'
import { logRows } from '../../ui/table/breakLog.ts'
import { earlierReplaySteps, projectStep } from '../../ui/table/logHistory.ts'
import { hasDetails, hasLogMetadata, type ChangeRow, type ChangeStep } from '../../ui/table/changeSummary.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { checkBoardDetails, checkStats } from './boardAudit.ts'
import { checkPaymentClaims, checkPayments, checkActionLinks } from './paymentAudit.ts'
import { checkCauses, checkOwners, ledger } from './receiptChecks.ts'

const decks = { ...library, ...worlds2026().decks }
const corp = Object.keys(decks).filter(id => decks[id].side === 'corp')
const runner = Object.keys(decks).filter(id => decks[id].side === 'runner')
const played = new Set<string>()
const series: string = isMainThread ? process.argv[2] ?? 'receipts' : workerData.series
const viewers = ['corp', 'runner', 'spectator', 'omni'] as const
const coverage = new Map(viewers.map(viewer => [viewer, {
  events: new Set<BoardEvent['kind']>(), resources: new Set<ResourceChange['kind']>(), facts: new Set<BoardReceipt['kind']>(),
}]))
let decisions = 0, details = 0, breaks = 0

function inspections(rows: ChangeRow[]) {
  return rows.flatMap(r => [
    ...(r.faces?.map(f => 'face ' + f.uid) ?? []),
    ...(r.revealed?.map(id => 'reveal ' + id) ?? []),
    ...(r.award ? ['award ' + r.award.id] : []),
    ...(r.destination ? [r.side + ' ' + r.destination + ' ' + r.label] : []),
  ]).sort()
}

function checkDisplay(view: View, batch: ChangeStep, lines: ReturnType<typeof logWindow>) {
  // Compare to the board even when the UI would skip this step entirely.
  const prices = view.boardReceipts?.filter(r => r.kind === 'price') ?? []
  assert.deepEqual(batch.prices ?? [], prices, 'Lost or changed price in log history')
  if (!hasDetails(batch)) {
    assert.equal(prices.length, 0, 'Price omitted from log history')
    return
  }
  const display = { ...batch, rows: logRows(batch) }
  const receipts = logReceipts(lines, view.logCount, [display])
  const rendered = [...receipts.values()].flat()
  const shown = rendered.flatMap(receipt => receipt.rows)
  const expected = batch.rows.flatMap(row => row.captioned ? [] : row.deltas)
  assert.deepEqual(shown.filter(r => r.price).map(r => [r.logAt, r.side]).sort(),
    prices.map(r => [r.at, lines[r.at - 1].side]).sort(), 'Lost, duplicated or misplaced price')
  for (const price of prices)
    assert.equal(price.parts.reduce((n, p) => n + p.amount, price.base), price.paid, 'Price breakdown must balance')
  const actual = shown.flatMap(row => row.deltas)
  // Subtotals collapse individual activations in the display only. Their
  // raw owners and amounts were already checked against the engine.
  const grouped = new Map<number, number>()
  for (const row of display.rows) for (const activation of row.activations ?? [])
    grouped.set(activation.at, row.logAt!)
  for (const group of batch.breaks ?? []) {
    // Hidden activations cannot have any visible rows of their own.
    for (let at = group.first; at < group.last; at++) assert.ok(!receipts.has(at))
    const paid = group.replaced.flatMap(row => row.deltas.filter(d => d.reason === 'paid'))
    for (const d of paid) if (typeof d.owner === 'number') grouped.set(d.owner, group.last)
    const total = paid.reduce((n, d) => n - d.amount, 0)
    assert.ok(group.caption.raw.endsWith(' · ' + total + '₡'), 'Wrong break total ' + group.caption.raw)
    assert.ok(group.details.every(row => row.logAt === group.last && shown.includes(row)))
    // A purely pool-funded break quotes the entire price in the headline.
    if (paid.every(d => d.kind === 'credits') && !group.details.some(r => r.deltas.length)) actual.push(...paid)
  }
  assert.deepEqual(ledger(actual, grouped), ledger(expected, grouped), 'Lost or duplicated detail after grouping')
  assert.deepEqual(inspections(shown), inspections(batch.rows), 'Lost or duplicated card detail')
  assert.deepEqual(rendered.flatMap(r => r.cascades?.map(c => c.seq) ?? []).sort(),
    batch.cascades?.map(c => c.seq).sort() ?? [], 'Lost or duplicated ice resolution')
  for (const [at, groups] of receipts) for (const group of groups) {
    for (const row of group.rows) assert.equal(row.logAt ?? row.drawAt, group.standalone ? undefined : at)
    for (const cascade of group.cascades ?? []) assert.equal(cascade.owner, at)
  }
  // A clipped parent must hide its details, never move them onto a neighbor.
  const offset = Math.max(0, lines.length - 12)
  if (offset) {
    const compact = logReceipts(lines.slice(offset), view.logCount, [display])
    for (const [at, group] of receipts) if (at > offset) assert.deepEqual(compact.get(at - offset), group)
    for (const at of compact.keys()) assert.ok(receipts.has(at + offset))
  }
}

function game(c: string, r: string, index: number) {
  const seed = series + '/' + c + '/' + r + '/' + index
  const g = new Match(seed, decks[c], decks[r], undefined, undefined, true)
  const memory: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
  let previous = g.frame()
  const lines = new Map(viewers.map(v => [v, logWindow(previous[v]!).slice()]))
  const plays = new Map(viewers.map(v => [v, new Map<EventRef, { event: Extract<BoardEvent, { kind: 'play' }>; position: number }>()]))
  const captions = new Map(viewers.map(v => [v, new Map<number, EventRef>()]))
  // All perspectives share these public keys, even if their captions
  // differ or the invoking copy has since left the board.
  const invocations = new Map<string, CardAction>()
  const checkAction = (action?: CardAction) => {
    if (!action) return
    assert.ok(validCardAction(action), 'Invalid card action')
    for (const side of ['corp', 'runner'] as const) {
      assert.ok(!g[side].deck.some(p => p.uid === action.uid), 'Action named a private deck handle')
      assert.ok(!g[side].hand.some(p => p.uid === action.uid), 'Action named a private hand handle')
    }
    const prior = invocations.get(action.key)
    if (prior) assert.deepEqual(action, prior, 'Action key changed its source')
    else invocations.set(action.key, action)
  }
  const links = new Map(viewers.map(v => {
    const opening = previous[v]!
    checkCauses(opening)
    for (const list of [opening.logMessages, opening.events, opening.boardReceipts, opening.resources, opening.statChanges, opening.cascades])
      for (const record of list ?? []) checkAction(record.action)
    checkAction(opening.resultAction)
    for (const e of opening.events ?? []) if (e.kind === 'play') {
      const ref = eventRef(opening, e)!
      plays.get(v)!.set(ref, { event: e, position: eventNumber(opening, e)! })
      captions.get(v)!.set(e.at, ref)
    }
    return [v, (opening.events ?? []).filter(e => 'role' in e)] as const
  }))
  const tape = [previous.omni!], summaries: ChangeStep[] = []
  const near: View['side'] = index % 2 ? 'corp' : 'runner'
  for (let step = 1; !g.winner; step++) {
    assert.ok(step <= 2200, 'Stalled game ' + seed)
    const side = g.actingSeat, turn = previous[side]
    const opponent = decks[side === 'corp' ? r : c]
    const key = choose(turn, 'hard', memory[side], opponent.cards, true, policyRoll(seed, turn, g.decisionNumber))
    const selected = turn.actions.find(a => a.key === key)
    g.apply(side, key)
    checkPaymentClaims(g)
    const frame = g.frame()
    for (const viewer of viewers) {
      const recorded = frame[viewer]!
      const view = viewer === 'omni' && recorded.side !== near ? { ...recorded, side: near } : recorded
      const prior = previous[viewer]!
      const before = prior.side === view.side ? prior : { ...prior, side: view.side }
      try {
        const { batch, lines: added } = projectStep(before, view, step, viewer === 'omni' ? 'replay' : 'live')
        const all = lines.get(viewer)!
        all.push(...added)
        assert.equal(all.length, view.logCount)
        const { rows, clickCosts } = batch
        const prices = new Map<number, number>()
        const price = (at: number, cost: number, side: View['side']) => {
          assert.ok(cost > 0 && !prices.has(at), 'Invalid or duplicate click cost')
          assert.equal(all[at - 1].side, side, 'Click cost attributed to the wrong seat')
          prices.set(at, cost)
        }
        const actions = boardEvents(before, view)
        assert.equal(actions.length, view.eventCount! - before.eventCount!, 'Dropped event from current decision')
        const kept = (view.events?.length ?? 0) - actions.length
        if (kept) assert.deepEqual(view.events!.slice(0, kept), before.events!.slice(-kept))
        for (const list of [added, actions, view.boardReceipts, view.resources, view.statChanges, view.cascades])
          for (const record of list ?? []) checkAction(record.action)
        checkAction(view.resultAction)
        const played = plays.get(viewer)!
        for (const e of actions) {
          if (e.kind === 'play') {
            const ref = eventRef(view, e)!
            played.set(ref, { event: e, position: eventNumber(view, e)! })
            captions.get(viewer)!.set(e.at, ref)
          }
          if ((e.kind === 'play' || e.kind === 'purge') && e.clickCost) price(e.at, e.clickCost, e.side)
        }
        for (const fact of view.boardReceipts ?? [])
          if (fact.kind === 'clickCost') price(fact.at, -fact.amount, fact.side)
        assert.deepEqual(new Map(clickCosts), prices)
        checkOwners(viewer, view, rows, before)
        checkPayments(before, view, selected)
        checkBoardDetails(before, view, rows)
        checkStats(before, view)
        const counter = rows.find(row => row.standalone === 'counter')
        assert.ok(!counter, 'Unrecorded counter change on ' + counter?.label)
        assert.ok(!rows.some(r => r.inferred), 'Unrecorded pool, tag or bad publicity change')
        checkDisplay(view, batch, all)
        details += rows.length
        const { events, resources, facts } = coverage.get(viewer)!
        // The spectator's projected hand contains placeholders. Compare
        // new public handles against the actual private hands and decks.
        const checkHandle = (uid: string) => {
          for (const side of ['corp', 'runner'] as const) {
            assert.ok(!g[side].deck.some(p => p.uid === uid), 'Exposed a deck handle')
            if (viewer !== 'omni' && viewer !== side)
              assert.ok(!g[side].hand.some(p => p.uid === uid), 'Exposed an opposing hand handle')
          }
        }
        // Keep all plays in this viewer's history so even an effect
        // outside the rolling window must point to a real earlier copy.
        const checkSource = (cause?: EffectCause, through = view.eventCount!, display = false) => {
          if (cause?.kind === 'sources') for (const card of cause.sources) checkSource(card, through, display)
          if (cause?.kind !== 'card') return
          if (cause.uid) checkHandle(cause.uid)
          const legacyCaption = display && typeof cause.playEvent !== 'string'
          assert.equal(legacyCaption ? cause.playEvent : cause.playAt, undefined)
          const ref = legacyCaption && cause.playAt !== undefined ? captions.get(viewer)!.get(cause.playAt) : cause.playEvent
          if (cause.playAt !== undefined) assert.ok(ref, 'Missing caption owner')
          if (ref === undefined) return
          const play = played.get(ref)
          assert.ok(play && (display ? play.event.at : play.position) <= through &&
            play.event.id === cause.id && play.event.uid === cause.uid,
            'Invalid play reference for ' + cause.id)
        }
        added.forEach((line, i) => checkSource(line.cause, all.length - added.length + i, true))
        for (const change of view.statChanges ?? []) {
          if (change.uid) checkHandle(change.uid)
          checkSource(change.cause)
        }
        for (const d of view.resources ?? []) {
          resources.add(d.kind)
          if (d.bankUid) checkHandle(d.bankUid)
          checkSource(d.cause)
        }
        for (const e of actions) {
          events.add(e.kind)
          if (e.kind === 'play') checkAction(e.grantedBy)
          if (e.kind === 'run' && e.replacedBy) checkHandle(e.replacedBy.uid)
          if (e.kind === 'look') assert.ok(viewer === e.side || viewer === 'omni', 'Private look exposed')
          if (e.kind === 'peek') assert.ok(viewer === (e.side === 'runner' ? 'corp' : 'runner') && !('ids' in e))
          checkSource(e.cause, eventNumber(view, e)! - 1)
          if ('role' in e) links.get(viewer)!.push(e)
        }
        for (const fact of view.boardReceipts ?? []) {
          facts.add(fact.kind)
          if ('uid' in fact) checkHandle(fact.uid)
        }
        if (viewer === 'omni') {
          tape.push(recorded)
          if (hasLogMetadata(batch)) summaries.push(batch)
          breaks += batch.breaks?.length ?? 0
        }
      } catch (error) {
        throw new Error([seed, 'step ' + step, viewer, selected?.label,
          ...view.log.slice(-4)].join(' · '), { cause: error })
      }
    }
    decisions++
    previous = frame
  }
  for (const viewer of viewers) checkActionLinks(lines.get(viewer)!, links.get(viewer)!)
  // Seek backwards from the final position so cached summaries also see
  // the original viewer changes, clipped windows and multiple encounters.
  for (const index of [tape.length - 1, Math.floor(tape.length / 2)]) {
    const end = tape[index].logCount!
    for (const count of [end, Math.min(end, 12)]) {
      const earlier = earlierReplaySteps(tape, index, count, near).reverse()
      assert.deepEqual(earlier, summaries.filter(b => b.step < index && b.logCount! >= end - count))
    }
  }
  played.add(c)
  played.add(r)
}

// The seeded opponents don't use Pelangi. Exercise the actual subtype
// choice between two consecutive puzzle frames, including the public view.
function checkSubtype() {
  const g = startPuzzle(findPuzzle('leapfrog')!, true)
  move(g, 'play', 'into_the_depths')
  move(g, /^R&D$/)
  move(g, /^Install a program during the run/)
  move(g, 'select', 'flux_capacitor')
  move(g, 'select', 'palisade')
  move(g, /^Spend a virus/, 'pelangi')
  const before = g.frame()
  move(g, /^barrier$/)
  const after = g.frame()
  for (const viewer of viewers) {
    const view = after[viewer]!
    const { batch: { rows } } = projectStep(before[viewer]!, view, 1, viewer === 'omni' ? 'replay' : 'live')
    checkOwners(viewer, view, rows, before[viewer]!)
    checkPayments(before[viewer]!, view)
    checkBoardDetails(before[viewer]!, view, rows)
    assert.match(view.log.at(-1)!, /Tithe gains barrier this encounter/)
    assert.deepEqual(rows.map(r => [r.label, r.logAt]), [['Tithe · barrier / sentry', view.logCount]])
    for (const fact of view.boardReceipts ?? []) coverage.get(viewer)!.facts.add(fact.kind)
  }
}

// A policy can decline a private look. Explicitly take it and check
// the same move from the opposing seat and both spectator modes.
function checkLook() {
  const g = fixture(true)
  g.active = 'runner'
  install(g, 'prognostic_q_loop')
  start(g)
  const expected = g.runner.deck.slice(0, 2).map(p => p.id)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.frame()
  g.apply('runner', before.runner.actions.find(a => a.answer === true)!.key)
  for (const viewer of viewers) {
    const events = boardEvents(before[viewer]!, g.project(viewer))
    assert.ok(!events.some(e => e.kind === 'peek'), 'Private Q-Loop answer exposed')
    const looks = events.filter(e => e.kind === 'look')
    assert.deepEqual(looks.map(e => e.ids), viewer === 'runner' || viewer === 'omni' ? [expected] : [])
    if (looks.length) coverage.get(viewer)!.events.add('look')
  }
  for (const side of ['corp', 'runner'] as const) {
    const other = side === 'corp' ? 'runner' : 'corp'
    const prior = g.project(other)
    g.lookAtTop(side, g[side].deck.slice(0, 2), { publicCount: true })
    const peek = boardEvents(prior, g.project(other)).find(e => e.kind === 'peek')
    assert.equal(peek?.count, 2)
    coverage.get(other)!.events.add('peek')
  }
}

// Preserve the two original seeded rounds. Rotate opponents within each
// compatible pool, then deal any new Corp lists the stride missed.
const schedule: [string, string][] = []
const scheduled = new Set<string>()
for (let round = 0; round < 2; round++) {
  let constructed = 0
  for (const r of runner) {
    const pool = corp.filter(c => canPair(decks[c], decks[r]))
    const c = pool.length === 1 ? pool[0] : pool[((constructed++ + round * runner.length) * 37 + round * 7) % pool.length]
    schedule.push([c, r])
    scheduled.add(c)
  }
}
for (const c of corp) if (!scheduled.has(c)) schedule.push([c, runner.find(r => canPair(decks[c], decks[r]))!])
const games = schedule.length

type Report = {
  completed: number[], played: typeof played, coverage: typeof coverage,
  decisions: number, details: number, breaks: number
}

function simulate(queue: Int32Array): Report {
  const completed: number[] = []
  for (;;) {
    const index = Atomics.add(queue, 0, 1)
    if (index >= games) break
    const [c, r] = schedule[index]
    game(c, r, index)
    completed.push(index)
  }
  return { completed, played, coverage, decisions, details, breaks }
}

async function parallel(count: number) {
  const queue = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT))
  const workers: Worker[] = []
  try {
    const reports = await Promise.all(Array.from({ length: count }, () => new Promise<Report>((resolve, reject) => {
      const worker = new Worker(new URL(import.meta.url), { workerData: { queue, series } })
      workers.push(worker)
      let report: Report | undefined
      worker.once('error', reject)
      worker.on('message', (value: Report) => {
        if (report) reject(Error('Duplicate log audit result'))
        report = value
      })
      worker.once('exit', code => {
        if (code === 0 && report) resolve(report)
        else reject(Error('Log audit worker exited without a successful result: ' + code))
      })
    })))
    const completed: number[] = []
    for (const result of reports) {
      completed.push(...result.completed)
      for (const deck of result.played) played.add(deck)
      for (const [viewer, { events, resources, facts }] of result.coverage) {
        const all = coverage.get(viewer)!
        for (const event of events) all.events.add(event)
        for (const fact of facts) all.facts.add(fact)
        for (const resource of resources) all.resources.add(resource)
      }
      decisions += result.decisions
      details += result.details
      breaks += result.breaks
    }
    assert.deepEqual(completed.sort((a, b) => a - b), schedule.map((_, i) => i))
  } finally {
    await Promise.all(workers.map(worker => worker.terminate()))
  }
}
// These lists are exhaustive at compile time and exercised at runtime.
// Keep events and board details distinct even when they share a name.
const eventKinds: Record<BoardEvent['kind'], true> = {
  effect: true, recover: true, transfer: true, prevent: true, psi: true, trace: true, play: true, resolve: true,
  forfeit: true, remove: true, score: true, steal: true, addToScore: true, discard: true, mulligan: true,
  reveal: true, aside: true, look: true, peek: true, shuffle: true, order: true, turn: true,
  purge: true, iceSwap: true, run: true, successfulRun: true,
  damage: true, draw: true, trash: true, sabotage: true, install: true, return: true,
}
const detailKinds: Record<BoardDetail['kind'], true> = {
  clicks: true, clickCost: true, price: true, counter: true, derez: true, flip: true, mark: true, move: true, rez: true, subtype: true,
}
const resourceKinds: Record<ResourceChange['kind'], true> = {
  credits: true, storedCredits: true, runCredits: true, badPub: true, tags: true,
}
if (isMainThread) {
  const workers = Number(process.env.TRACE7_AUDIT_WORKERS ?? 1)
  assert.ok(Number.isInteger(workers) && workers >= 1 && workers <= 4)
  checkSubtype()
  checkLook()
  if (workers === 1) schedule.forEach(([c, r], i) => game(c, r, i))
  else await parallel(workers)
  assert.equal(played.size, Object.keys(decks).length)
  for (const [viewer, { events, resources, facts }] of coverage) {
    const expected = new Set(Object.keys(eventKinds))
    if (viewer === 'spectator') expected.delete('look')
    if (viewer === 'omni' || viewer === 'spectator') expected.delete('peek')
    assert.deepEqual(events, expected, viewer + ' event coverage')
    assert.deepEqual(resources, new Set(Object.keys(resourceKinds)), viewer + ' resource coverage')
    assert.deepEqual(facts, new Set(Object.keys(detailKinds)), viewer + ' board detail coverage')
  }
  console.log({ games, targetedDecisions: 2, decks: played.size, decisions, projections: decisions * viewers.length, details, breaks,
    boardEvents: Object.keys(eventKinds).length, boardDetails: Object.keys(detailKinds).length,
    resources: Object.keys(resourceKinds).length })
} else {
  parentPort!.postMessage(simulate(workerData.queue))
}
