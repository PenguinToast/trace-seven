import assert from 'node:assert/strict'
import { boostOwner, resourceBank } from '../../engine/recordedLinks.ts'
import { checkPool } from './creditAudit.ts'
import { validEffectCause } from '../../engine/effectCause.ts'
import { gain, type Message } from '../../engine/logMessages.ts'
import type { Viewer } from '../../engine/projection.ts'
import { boardEvents, newLogMessages } from '../../logEvents.ts'
import type { EffectCause, ResourceChange, View } from '../../types.ts'
import type { ChangeRow } from '../../ui/table/changeSummary.ts'

// Group like debits only. Equal prices on different actions, two copies
// of a card, and a payment followed by a refund must remain distinguishable.
export function ledger(changes: ResourceChange[], grouped?: Map<number, number>) {
  const totals = new Map<string, number>()
  for (const d of changes) {
    const owner = typeof d.owner === 'number' ? grouped?.get(d.owner) ?? d.owner : d.owner
    const account = [owner, d.side, d.kind, d.reason, d.activation, Math.sign(d.amount),
      d.sourceUid, d.sourceId, d.source, resourceBank(d) ?? d.bank, d.cause && JSON.stringify(d.cause)].join('|')
    totals.set(account, (totals.get(account) ?? 0) + d.amount)
  }
  return totals
}

// An effect from a subroutine points to its instruction. Earlier entries
// may have scrolled out or predate causes. Never infer a source for them.
function rootCause(view: View, cause?: EffectCause) {
  let latest = view.logCount!
  const start = latest - view.log.length
  while (cause?.kind === 'entry') {
    assert.ok(cause.at <= latest, 'Forward cause in parent chain')
    latest = cause.at - 1
    cause = view.logMessages![latest - start]?.cause
  }
  return cause
}

// Every new root declares one cause. Captions are dense and viewer-local,
// so strictly backward links cannot dangle or form a cycle, even after
// their parent has scrolled out. A silent event can follow its anchor.
export function checkCauses(view: View, previous?: View) {
  const count = view.logCount!
  const check = (cause: unknown, latest: number, label: string) => {
    assert.ok(validEffectCause(cause), 'Missing or invalid cause on ' + label)
    if (cause.kind === 'entry') assert.ok(cause.at <= latest, 'Forward cause on ' + label)
  }
  for (const change of view.statChanges ?? []) check(change.cause, count, change.stat)
  const added = newLogMessages(previous, view)
  for (const [i, line] of added.entries()) check(line.cause, count - added.length + i, line.raw)
  const events = previous ? boardEvents(previous, view) : view.events ?? []
  for (const event of events) {
    assert.ok(Number.isSafeInteger(event.at) && event.at >= 0 && event.at <= count, 'Invalid event ordinal')
    const line = !event.offset && view.logMessages![event.at - count + view.log.length - 1]
    const cause = event.cause
    check(cause, event.at, event.kind)
    if (line) assert.deepEqual(cause, line.cause, 'Caption and event disagree on ' + event.kind)
    if ('role' in event) assert.deepEqual(cause, { kind: 'entry', at: event.owner }, 'Wrong action cause on ' + event.kind)
    if ('source' in event && event.source) {
      const source = rootCause(view, cause)
      if (!source) continue
      assert.ok(source.kind === 'card' && source.id === event.source, 'Wrong source on ' + event.kind)
      if ('sourceUid' in event && event.sourceUid) assert.equal(source.uid, event.sourceUid, 'Wrong source copy on ' + event.kind)
    }
  }
  for (const change of view.resources ?? []) {
    if (typeof change.owner === 'number') assert.equal(change.cause, undefined, 'Duplicate resource cause')
    else check(change.cause, count, change.source)
  }
}

// Compare in emission order so equal changes cannot be swapped or
// combined. An action can both remove a tag and spend credits.
function checkCounters(previous: View, view: View) {
  const expected: unknown[] = []
  const events = boardEvents(previous, view)
  for (const [i, line] of newLogMessages(previous, view).entries()) {
    const at = previous.logCount! + i + 1
    const parts = line.message.key === '@join'
      ? Object.values(line.message.args!).filter((m): m is Message => typeof m === 'object')
      : [line.message]
    if (line.tagChange) {
      const tags = parts.find(m => m.args?.tags)?.args?.tags
      assert.ok(typeof tags === 'object' && typeof tags.args?.n === 'number', line.raw)
      expected.push([at, 'runner', 'tags', line.tagChange === 'gain' ? tags.args.n : -tags.args.n])
    }
    const counter = parts[0].args?.counter
    if (typeof counter === 'object' && counter.key === '{n} bad publicity') {
      assert.ok(typeof counter.args?.n === 'number', line.raw)
      expected.push([at, 'corp', 'badPub', parts[0].key === 'Corp takes {counter}' ? counter.args.n : -counter.args.n])
    }
    const event = events.find(e => !e.offset && e.at === at)
    if (event?.kind === 'run' && event.start?.badPub)
      expected.push([at, 'runner', 'runCredits', event.start.badPub])
    const grant = parts.find(m => m.key === '{credits} for this run')?.args?.credits
    if (typeof grant === 'object') expected.push([at, 'runner', 'runCredits', grant.args?.n])
  }
  const recorded = (view.resources ?? []).filter(d => d.kind === 'tags' || d.kind === 'badPub' ||
    (d.kind === 'runCredits' && !d.reason))
  assert.deepEqual(recorded.map(d => [d.owner, d.side, d.kind, d.amount]), expected, 'Misplaced tag, bad publicity or run credit')
}

// Run for every live projection seen by the rules suite, even if the fixture
// edits the board directly, skips decisions or projects the same state twice.
export function checkOwners(viewer: Viewer, view: View, rows: ChangeRow[], previous?: View) {
  assert.equal(view.receipts, true, 'A live game used legacy placement')
  const { logCount: count, logMessages: lines } = view
  assert.ok(lines && lines.length === view.log.length, 'Missing structured log')
  assert.ok(count !== undefined && Number.isSafeInteger(count) && count >= lines.length, 'Invalid log count')
  const parent = (at: number) => {
    assert.ok(Number.isSafeInteger(at) && at > 0 && at <= count, 'Invalid ' + viewer + ' log owner ' + at)
    // An interrupted resolution may point back beyond the rolling window.
    return lines[at - count + lines.length - 1]
  }
  const draws = new Set<number>()
  for (const event of view.events ?? []) {
    if (event.kind === 'draw') {
      draws.add(event.at)
      if (viewer !== 'omni' && viewer !== event.side) assert.equal(event.uids, undefined, 'Private draw exposed')
    }
    if (event.kind === 'transfer' && event.revealed) {
      const at = event.revealAt ?? event.at
      assert.ok(at <= event.at)
      const first = view.events![0]
      if (at > first.at || (at === first.at && !first.offset))
        assert.ok(view.events!.some(e => e.kind === 'reveal' && e.at === at), 'Missing reveal')
      if (viewer !== 'omni' && viewer !== event.side) assert.equal(event.handUid, undefined, 'Private transfer exposed')
    }
    if (event.kind === 'trash') {
      if (event.zone === 'hand' && viewer !== 'omni' && viewer !== event.side)
        assert.equal(event.uid, undefined, 'Private trash handle exposed')
      if (event.owner !== undefined || event.role !== undefined) {
        assert.ok(event.owner && event.owner < event.at && (event.role === 'cost' || event.role === 'result'),
          'Invalid trash action link')
        parent(event.owner)
      }
    }
    if (event.kind === 'resolve' && event.owner !== undefined) {
      assert.ok(event.offset && event.owner <= event.at)
      parent(event.owner)
    }
    if (event.kind === 'run' && event.boost && event.cause?.kind === 'entry') {
      assert.equal(event.boost.paymentAt, undefined, 'Duplicate boost owner')
      const owner = boostOwner(event)!
      const line = parent(owner)
      if (line && previous?.logCount !== undefined && owner > previous.logCount)
        assert.ok(line.kind === 'economy' || view.boardReceipts?.some(r =>
          r.kind === 'counter' && r.at === owner && r.amount < 0), 'Boost attached to ' + line.raw)
    }
    if ((event.kind === 'play' || event.kind === 'purge') && event.clickCost !== undefined) {
      assert.ok(event.clickCost > 0)
      parent(event.at)
    }
  }
  for (const fact of view.boardReceipts ?? []) {
    const line = parent(fact.at)
    assert.ok(!('cause' in fact), 'Duplicate board detail cause')
    if (line && fact.kind === 'subtype') assert.equal(line.kind, 'ice', 'Subtype attached to ' + line.raw)
  }
  const payments = new Map<number, number>()
  checkPool(view, parent, previous)
  if (previous) checkCounters(previous, view)
  for (const d of view.resources ?? []) {
    if (typeof d.owner !== 'number') {
      assert.ok(d.owner && d.owner !== 'legacy', 'Unclassified resource change ' + JSON.stringify(d))
      continue
    }
    const line = parent(d.owner)
    if (d.fundingAt !== undefined) {
      const funding = parent(d.fundingAt)
      assert.equal(d.reason, 'paid')
      if (funding) assert.equal(funding.message.key, 'Spent {credits} from {card}')
    }
    if (!line) continue
    assert.ok(!draws.has(d.owner) && line.turn === undefined, 'Resource attached to ' + line.raw)
    if (d.kind === 'tags') assert.equal(line.tagChange, d.amount > 0 ? 'gain' : 'loss', line.raw)
    const head = line.message.key === '@join' ? line.message.args?.[0] : line.message
    if (typeof head !== 'object') continue
    if (d.reason !== 'paid') continue
    assert.doesNotMatch(head.key, /^(Runner|Corp) (gains|loses) \{credits\}/, 'Payment attached to ' + line.raw)
    if (/^(Runner|Corp) (pays|spends|rezzes) /.test(head.key)) {
      assert.ok(head.key.toLowerCase().startsWith(d.side), 'Wrong payer for ' + line.raw)
      const price = head.args?.credits
      if (typeof price === 'object' && typeof price.args?.n === 'number') {
        payments.set(d.owner, (payments.get(d.owner) ?? price.args.n) + d.amount)
      }
    }
  }
  for (const [at, remainder] of payments) assert.equal(remainder, 0, 'Incorrect funding for ' + parent(at)?.raw)
  for (const cascade of view.cascades ?? []) {
    assert.ok(typeof cascade.owner === 'number', 'Missing ice instruction owner for ' + cascade.ice.id)
    assert.ok(!('cause' in cascade), 'Duplicate ice instruction cause')
    const line = parent(cascade.owner)
    if (line) assert.equal(line.kind, 'ice', 'Instruction attached to ' + line.raw)
    const source = rootCause(view, line?.cause)
    if (source && source.kind !== 'hidden') {
      assert.ok(source.kind === 'card' && source.id === cascade.ice.id, 'Wrong ice instruction source')
      if (source.uid) assert.equal(source.uid, cascade.ice.uid, 'Wrong ice instruction copy')
    }
  }
  for (const row of rows) {
    const at = row.logAt ?? row.drawAt
    if (at !== undefined) {
      parent(at)
      assert.ok(!row.standalone, 'Contradictory placement for ' + row.label)
    } else assert.ok(row.standalone || row.captioned, 'Unclassified detail ' + row.label)
    if (row.drawAt !== undefined) {
      assert.equal(at, row.drawAt)
      assert.ok(draws.has(at), 'Missing draw event for ' + row.label)
      if (viewer !== 'omni' && viewer !== row.side) assert.ok(!row.faces?.length, 'Private draw attached')
    }
    if (row.inferred) assert.equal(at, undefined, 'Inferred balance attached to an action')
    else for (const delta of row.deltas) {
      if (row.captioned) {
        assert.ok(at && delta.kind === 'credits' && delta.amount > 0 && !delta.reason, 'Hidden payment or transfer')
        if (delta.sourceId) {
          const line = parent(at)
          assert.ok(line && line.side === delta.side && line.kind === 'economy', 'Hidden gain without its caption')
          assert.equal(line.message.key, '@join')
          assert.deepEqual(line.message.args?.[0], gain(delta.side, delta.amount), 'Wrong refund amount')
          assert.deepEqual(line.message.args?.[1], delta.sourceMessage, 'Wrong refund source')
          assert.ok(delta.sourceUid && delta.activation === 'refund', 'Hidden gain without its full break')
        } else assert.ok(delta.activation === 'credit' || delta.activation === 'system', 'Hidden gain without an explicit caption')
      }
      assert.equal(at ?? row.standalone, delta.owner, 'Misplaced resource change ' + row.label)
    }
  }
  assert.deepEqual(ledger(rows.flatMap(r => r.inferred ? [] : r.deltas)), ledger(view.resources ?? []),
    'Summary changed the ledger')
  checkCauses(view, previous)
}
