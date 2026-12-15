import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { trashed } from '../../engine/logMessages.ts'
import { cardName, joinMessages, cardMention, msg, serverName } from '../../engine/messages.ts'
import { boardEvents, eventMessage, newLogMessages } from '../../logEvents.ts'
import type { Face, StatChange, View } from '../../types.ts'
import type { ChangeRow } from '../../ui/table/changeSummary.ts'

// Start from the viewer's events, independently of the summary. Two equal
// draws, trash effects or rewards still need two distinct parents. Check the
// rows before compact captions and verbatim details are folded for display.
export function checkBoardDetails(previous: View, view: View, rows: ChangeRow[]) {
  const events = boardEvents(previous, view)
  const draws = events.filter(e => e.kind === 'draw')
  const announced = newLogMessages(previous, view).flatMap(({ message, side }, i) => {
    const head = message.key === '@join' ? message.args?.[0] : message
    if (typeof head !== 'object' || !/^(Corp|Runner) draws \{n\} cards?$/.test(head.key)) return []
    return [[previous.logCount! + i + 1, side, head.args?.n]]
  })
  assert.deepEqual(draws.map(e => [e.at, e.side, e.count]), announced, 'Draw events disagree with the transcript')
  const dealt = rows.filter(r => r.drawAt !== undefined)
  assert.equal(dealt.length, draws.length, 'Missing or duplicated draw')
  for (const [i, event] of draws.entries()) {
    const row = dealt[i]
    assert.equal(row.side, event.side)
    assert.equal(row.drawAt, event.at, 'Misplaced draw')
    assert.equal(row.logAt, event.at, 'Misplaced draw')
    if (event.source) {
      const card = cards[event.source]
      const source = cardMention(eventMessage(view, event)?.message, card)
      assert.ok(source, 'Wrong draw source')
      assert.deepEqual(cardMention(row.labelMessage, card), source, 'Wrong printed draw source')
    }
    // A drawn card can leave the hand in the same decision. Only the
    // near seat can inspect copies still present under their draw handles.
    const faces = event.side === view.side ? (event.uids ?? []).flatMap(uid =>
      view[event.side].hand.filter(f => f.uid === uid && f.id)) : []
    assert.deepEqual(row.faces, faces, 'Wrong or private card on a draw')
    if (faces.length) assert.ok(!row.captioned, 'Suppressed visible draw')
  }

  // A trash can have a public card name, be anonymous, or remove the card
  // from the game. Match the viewer's structured message without reading
  // hidden information or depending on translated text.
  for (const event of events) {
    if (event.kind !== 'trash') continue
    const line = eventMessage(view, event)!
    const name = event.id ? trashed(cardName(cards[event.id])) : line.message
    const detail = event.removed ? joinMessages([name, msg('Removed from game')]) : name
    const trash = rows.filter(r => r.logAt === event.at && r.side === event.side &&
      (r.logMessage || r.labelMessage?.key === detail.key) && !r.deltas.length)
    assert.equal(trash.length, 1, 'Missing or duplicated trash on ' + line.raw)
    assert.deepEqual(trash[0].logMessage?.message ?? trash[0].labelMessage, detail, 'Wrong trashed card')
    if (!event.removed) {
      assert.equal(trash[0].movement?.owner, event.owner, 'Wrong trash action')
      assert.equal(trash[0].movement?.role, event.role, 'Wrong trash role')
    }
  }

  // A paid play may absorb its own destination. When an operation
  // resumes in another decision, its resolution can point further back.
  const destinations: string[] = []
  for (const e of events) {
    if (e.kind === 'resolve') {
      const play = events.find(p => p.kind === 'play' && p.uid === e.uid)
      destinations.push([e.owner ?? play?.at ?? (e.offset ? undefined : e.at), e.side, e.destination].join('/'))
    } else if (e.kind === 'forfeit' || (e.kind === 'remove' && e.id))
      destinations.push([e.offset ? undefined : e.at, e.side, 'removed'].join('/'))
  }
  const placed = rows.flatMap(r => r.destination ? [[r.logAt, r.side, r.destination].join('/')] : [])
  assert.deepEqual(placed.sort(), destinations.sort(), 'Incorrect card destination or parent')

  // A mark can disappear before the end of the decision. A surviving
  // mark has one public owner, even when it repeats on the next turn.
  for (const fact of view.boardReceipts ?? []) {
    if (fact.kind !== 'mark' || fact.at <= previous.logCount!) continue
    const site = view.servers.find(s => s.id === fact.server && s.marked)
    if (!site) continue
    const marked = rows.filter(r => r.logAt === fact.at && r.side === 'runner')
    assert.equal(marked.length, 1, 'Missing or duplicated mark')
    assert.deepEqual(marked[0].labelMessage, msg('Marked {0}', serverName(site.label)))
  }

  // These typed details survive independently of how the log phrases them.
  const expected: unknown[] = [], actual: unknown[] = []
  for (const e of events) {
    const at = e.offset ? undefined : e.at
    switch (e.kind) {
      case 'score': case 'steal': case 'addToScore': expected.push([at, e.side, 'award', e]); break
      case 'reveal': if (e.ids?.length) expected.push([at, e.side, 'reveal', e.ids]); break
      case 'sabotage': if (e.ids) expected.push([at, e.side, 'sabotage', e.ids]); break
      case 'psi': expected.push([at, 'corp', 'bid', e]); break
      case 'trace': expected.push([at, 'runner', 'bid', undefined]); break
      case 'prevent': expected.push([at, e.side, 'prevent']); break
      case 'run': case 'successfulRun':
        if (e.outcome) expected.push([at, 'runner', 'outcome', e.outcome])
        else if (e.kind === 'run' && e.blockedSteal) expected.push([at, 'runner', 'blocked', e.blockedSteal])
        else if (e.kind === 'run' && e.bypass) expected.push([at, e.side, 'bypass'])
        break
    }
  }
  for (const r of rows) {
    const at = r.logAt
    if (r.award) actual.push([at, r.side, 'award', r.award])
    if (r.revealed) actual.push([at, r.side, 'reveal', r.revealed])
    if (r.drawAt === undefined && r.faces)
      actual.push([at, r.side, 'sabotage', r.faces.map(f => f.id)])
    if (r.bidResult) actual.push([at, r.side, 'bid', r.psi])
    if (r.prevention) actual.push([at, r.side, 'prevent'])
    if (r.outcome) actual.push([at, r.side, 'outcome', r.outcome])
    if (r.blockedSteal) actual.push([at, r.side, 'blocked', r.blockedSteal])
    if (r.bypass) actual.push([at, r.side, 'bypass'])
  }
  assert.deepEqual(actual, expected, 'Missing, misplaced or duplicated board detail')
}

// Compare projections as an independent oracle. The client must be able
// to replay each change without doing this comparison itself.
export function checkStats(previous: View, view: View) {
  const changes = view.statChanges
  assert.ok(changes, 'Missing stat receipts')
  const check = (stat: StatChange['stat'], target: string, from: unknown, to: unknown) => {
    if (from === undefined || to === undefined) return
    const steps = changes.filter(c => c.stat === stat && (c.uid ?? c.side) === target)
    if (!steps.length && from === to) return
    for (const step of steps) {
      assert.deepEqual(step.from, from, 'Discontinuous ' + stat + ' on ' + target)
      from = step.to
    }
    assert.deepEqual(from, to, 'Unrecorded ' + stat + ' on ' + target)
  }
  const events = boardEvents(previous, view)
  const counters = (before: Face | undefined, after: Face) => {
    if (!before?.counters && !after.counters) return
    for (const key of new Set([...Object.keys(before?.counters ?? {}), ...Object.keys(after.counters ?? {})])) {
      if (key === 'credit') continue // Reconciled separately by the resource ledger audit.
      const kind = key === 'hostedBadPub' ? 'badPub' : key
      let total = before?.counters?.[key] ?? 0
      for (const r of view.boardReceipts ?? [])
        if (r.kind === 'counter' && r.uid === after.uid && r.counter === kind) total += r.amount
      if (kind === 'virus') for (const e of events) if (e.kind === 'purge')
        total -= e.removed?.find(c => c.uid === after.uid)?.amount ?? 0
      assert.equal(total, after.counters?.[key] ?? 0, 'Unrecorded ' + kind + ' on ' + (after.id ?? after.uid))
    }
  }
  if (previous.mission && view.mission)
    check('mission', view.active, previous.mission, view.mission)
  for (const s of ['corp', 'runner'] as const) {
    for (const f of view[s].scored) counters(previous[s].scored.find(a => a.uid === f.uid), f)
    for (const stat of ['handSize', 'maxMemory', 'goal'] as const)
      check(stat, s, previous[s][stat], view[s][stat])
    let from = previous[s].points
    for (const e of events) if ('points' in e && e.side === s) from += e.points ?? 0
    check('points', s, from, view[s].points)
  }
  // An installed card that moves into a holding area loses its counters
  // on leaving play. Moving an installed trojan keeps its counters.
  const tree = (f: Face): Face[] => f.hostedState === 'held' ? [] : [f, ...f.hosted?.flatMap(tree) ?? []]
  const inPlay = (v: View) => [v.corp.identity, v.runner.identity, ...v.rig,
    ...v.servers.flatMap(s => [...s.root, ...s.ice])].flatMap(tree)
  const prior = new Map(inPlay(previous).map(f => [f.uid, f]))
  for (const f of inPlay(view)) {
    const a = prior.get(f.uid)
    counters(a, f)
    if (!a) continue
    for (const stat of ['strength', 'advancement', 'iceTypes'] as const) {
      if (!a.id || !f.id) assert.ok(!changes.some(c => c.uid === f.uid && c.stat === stat), 'Private ' + stat)
      check(stat, f.uid, a[stat], f[stat])
    }
    check('suppression', f.uid, Number(!!a.suppressed), Number(!!f.suppressed))
    if (a.rezzed && f.rezzed && a.subs && f.subs)
      check('subroutines', f.uid, a.subs.map(s => s.labelMessage), f.subs.map(s => s.labelMessage))
  }
}
