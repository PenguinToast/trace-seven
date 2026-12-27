import assert from 'node:assert/strict'
import { eventByRef, eventNumber, eventPosition } from '../../engine/eventWindow.ts'
import { resourceBank } from '../../engine/recordedLinks.ts'
import { checkPool } from './creditAudit.ts'
import { validEffectCause, validEventRef } from '../../engine/effectCause.ts'
import { gain, type Message } from '../../engine/logMessages.ts'
import { boardEvents, newLogMessages } from '../../logEvents.ts'
import type { EffectCause, EventRef, ResourceChange, Side, View } from '../../types.ts'
import type { ChangeRow } from '../../ui/table/changeSummary.ts'

// Group like debits only. Equal prices on different actions, two copies
// of a card, and a payment followed by a refund must remain distinguishable.
export function ledger(changes: ResourceChange[], grouped?: Map<number, number>) {
  const totals = new Map<string, number>()
  for (const d of changes) {
    const owner = typeof d.owner === 'number' ? grouped?.get(d.owner) ?? d.owner : d.owner
    const subtotal = typeof d.owner === 'number' && grouped?.has(d.owner)
    const account = [owner, d.side, d.kind, d.reason, d.activation, Math.sign(d.amount),
      d.sourceUid, d.sourceId, d.source, resourceBank(d) ?? d.bank, !subtotal && d.cause && JSON.stringify(d.cause)].join('|')
    totals.set(account, (totals.get(account) ?? 0) + d.amount)
  }
  return totals
}

function checkedPosition(view: View, ref: EventRef, last: number) {
  assert.ok(validEventRef(ref), 'Missing or invalid event owner')
  const position = eventPosition(view, ref)
  if (position === undefined) {
    assert.ok(view.eventCount! > (view.events?.length ?? 0), 'Missing event in a complete history')
    return
  }
  assert.ok(position <= last, 'Forward event in parent chain')
  return position
}

// An effect from a subroutine points to its instruction. Earlier entries
// may have scrolled out or predate causes. Never infer a source for them.
function rootCause(view: View, cause?: EffectCause) {
  let latest = view.eventCount!
  while (cause?.kind === 'event') {
    const position = checkedPosition(view, cause.event, latest)
    if (position === undefined) return
    latest = position - 1
    cause = eventByRef(view, cause.event)?.cause
  }
  return cause
}

// A caption uses its own display position. If the event's parent is
// still in view, it must be the exact event that owns that caption.
function checkAnchor(view: View, event: EventRef | undefined, at: number | undefined) {
  assert.ok(event, 'Missing event owner')
  checkedPosition(view, event, view.eventCount!)
  assert.ok(at && Number.isSafeInteger(at) && at <= view.logCount!, 'Missing or invalid display owner')
  const owner = eventByRef(view, event)
  if (owner) {
    assert.equal(owner.at, at, 'Mismatched display owner')
    assert.ok(!owner.offset, 'A silent event cannot own a caption')
  }
  return owner
}

function checkDisplayCause(view: View, cause: EffectCause, display?: EffectCause) {
  if (cause.kind === 'event' && typeof cause.event === 'number') {
    assert.ok(display?.kind === 'entry')
    checkAnchor(view, cause.event, display.at)
  } else if (cause.kind === 'card' && typeof cause.playEvent === 'number') {
    assert.ok(display?.kind === 'card')
    const { playEvent, ...source } = cause
    const { playAt, ...name } = display
    assert.deepEqual(source, name)
    checkAnchor(view, playEvent, playAt)
  } else if (cause.kind === 'sources') {
    assert.ok(display?.kind === 'sources' && display.sources.length === cause.sources.length)
    cause.sources.forEach((c, i) => checkDisplayCause(view, c, display.sources[i]))
  } else assert.deepEqual(cause, display)
}

// A new event may only point backwards, even if its parent has left
// the window. Resources and stats can belong to the latest event.
export function checkCauses(view: View, previous?: View) {
  const count = view.logCount!
  const check = (cause: unknown, through: number, label: string) => {
    assert.ok(validEffectCause(cause), 'Missing or invalid cause on ' + label)
    assert.ok(cause.kind !== 'entry', 'Caption used for semantic cause on ' + label)
    if (cause.kind === 'event') checkedPosition(view, cause.event, through)
    return cause
  }
  for (const change of view.statChanges ?? []) check(change.cause, view.eventCount!, change.stat)
  const added = newLogMessages(previous, view)
  for (const [i, line] of added.entries()) {
    const cause = line.cause
    // Supplemental location hints and result notices need no source.
    // An actual event or invocation must still carry its cause.
    if (!cause && !line.action && (line.kind === 'other' || line.kind === 'result')) {
      assert.ok(!view.events?.some(e => !e.offset && e.at === count - added.length + i + 1),
        'Unattributed event on ' + line.raw)
      continue
    }
    assert.ok(validEffectCause(cause), 'Invalid display cause on ' + line.raw)
    if (cause.kind === 'event') {
      assert.equal(typeof cause.event, 'string')
      checkedPosition(view, cause.event, view.eventCount!)
    }
    if (cause.kind === 'entry') assert.ok(cause.at <= count - added.length + i, 'Forward display cause on ' + line.raw)
  }
  const events = previous ? boardEvents(previous, view) : view.events ?? []
  for (const event of events) {
    assert.ok(Number.isSafeInteger(event.at) && event.at >= 0 && event.at <= count, 'Invalid event caption')
    const line = !event.offset && view.logMessages![event.at - count + view.log.length - 1]
    const cause = check(event.cause, eventNumber(view, event)! - 1, event.kind)
    if (line) {
      if (event.kind === 'remove' && cause.kind === 'event' && line.cause?.kind === 'card') {
        // A trash replacement points to the original movement. The
        // caption names the action that removed that copy.
        const trash = eventByRef(view, cause.event)
        if (trash) {
          assert.equal(trash.kind, 'trash')
          if (trash.kind === 'trash' && trash.uid) assert.equal(trash.uid, event.uid)
        }
        if (line.action) {
          assert.equal(line.cause.id, line.action.id)
          assert.equal(line.cause.uid, line.action.uid)
        }
      } else checkDisplayCause(view, cause, line.cause)
      assert.deepEqual(event.action, line.action)
    }
    if ('role' in event) {
      assert.ok(cause.kind === 'event', 'Missing action cause on ' + event.kind)
      checkAnchor(view, cause.event, event.owner)
    }
    if ('source' in event && event.source) {
      const source = rootCause(view, cause)
      if (!source) continue
      assert.ok(source.kind === 'card' && source.id === event.source, 'Wrong source on ' + event.kind)
      if ('sourceUid' in event && event.sourceUid) assert.equal(source.uid, event.sourceUid, 'Wrong source copy on ' + event.kind)
    }
  }
  for (const change of view.resources ?? []) {
    const cause = check(change.cause, view.eventCount!, change.source)
    if (typeof change.owner === 'number') {
      assert.ok(cause.kind === 'event', 'Missing payment or gain event')
      const owner = checkAnchor(view, cause.event, change.owner)
      if (owner?.action) assert.deepEqual(change.action, owner.action)
    }
    if (change.fundingEvent || change.fundingAt) {
      const funding = checkAnchor(view, change.fundingEvent, change.fundingAt)
      if (funding) assert.ok(funding.kind === 'effect' && funding.type === 'funding')
    }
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

// Run for every projection in the receipt audit, even if the fixture
// edits the board directly, skips decisions or projects the same state twice.
export function checkOwners(viewer: Side | 'omni' | 'spectator', view: View, rows: ChangeRow[], previous?: View) {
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
    if (event.kind === 'run' && event.boost && event.cause?.kind === 'event') {
      const owner = eventByRef(view, event.cause.event)?.at
      if (!owner) continue
      checkAnchor(view, event.cause.event, owner)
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
    checkAnchor(view, fact.event, fact.at)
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
    const event = checkAnchor(view, cascade.event, cascade.owner)
    if (event) assert.deepEqual(cascade.action, event.action, 'Wrong ice instruction action')
    const source = rootCause(view, event?.cause)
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
