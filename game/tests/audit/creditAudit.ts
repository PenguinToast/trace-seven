import assert from 'node:assert/strict'
import { resourceBank } from '../../engine/recordedLinks.ts'
import { heistCards } from '../../heist/physical.ts'
import { cards } from '../../catalog.ts'
import { card, credits, msg, namedCard, type StructuredLog } from '../../engine/logMessages.ts'
import { boardEvents, newLogMessages } from '../../logEvents.ts'
import type { Face, ResourceChange, View } from '../../types.ts'

// Inspect the structured message slots, including Heist rewards that put
// the source first and can combine a credit gain with another benefit.
function poolCaption({ message }: StructuredLog) {
  const joined = message.key === '@join'
  const head = joined ? message.args?.[0] : message
  const tail = joined ? message.args?.[1] : undefined
  for (const clause of [head, tail]) {
    if (typeof clause !== 'object') continue
    const match = /^(Corp|Runner) (gains|loses) (?:\{clicks\} and )?\{credits\}(?: and |$)/.exec(clause.key)
    if (match) return {
      side: match[1].toLowerCase(), positive: match[2] === 'gains', amount: clause.args?.credits,
      source: clause === head ? tail : head, system: clause !== head,
    }
  }
}

// Public accounts must balance by copy, even on a load or withdrawal.
// A privately known, facedown bank cannot publish its handle.
function checkBanks(previous: View, view: View, parent: (at: number) => StructuredLog | undefined) {
  const slots = new Map<string, { id?: string; delta: number }>()
  const privatePrints = new Set<string>()
  function visit(face: Face, sign: number) {
    if (face.facedown && face.id) privatePrints.add(face.id)
    const slot = slots.get(face.uid)
    const amount = sign * (face.counters?.credit ?? 0)
    if (slot) {
      slot.delta += amount
      slot.id ??= face.id
    } else slots.set(face.uid, { id: face.id, delta: amount })
    for (const child of face.hosted ?? []) visit(child, sign)
  }
  for (const board of [previous, view]) {
    const sign = board === previous ? -1 : 1
    // A scored agenda keeps its UID, owner and counters when it changes sides.
    for (const player of [board.corp, board.runner]) {
      visit(player.identity, sign)
      for (const face of player.scored) visit(face, sign)
      for (const face of player.other) visit(face, sign)
    }
    for (const site of board.servers) for (const face of [...site.ice, ...site.root]) visit(face, sign)
    for (const face of board.rig) visit(face, sign)
  }
  const banks = (view.resources ?? []).filter(d => d.kind === 'storedCredits')
  const actions = new Map<number, { id?: string; uid?: string; run?: boolean }>()
  if (banks.some(d => d.amount > 0)) {
    for (const e of boardEvents(previous, view)) {
      if (e.kind === 'install' || e.kind === 'play') actions.set(e.at, e)
      if (e.kind === 'run' && e.start) actions.set(e.at, { id: e.start.sourceId, uid: e.start.sourceUid, run: true })
    }
    for (const e of view.boardReceipts ?? []) {
      if (e.kind === 'rez') actions.set(e.at, { id: slots.get(e.uid)?.id, uid: e.uid })
      if (e.kind !== 'clicks' || e.amount >= 0) continue
      const source = parent(e.at)?.message.args?.[1]
      if (typeof source === 'object' && source.key === '@card')
        actions.set(e.at, { id: namedCard(String(source.args?.[0]))?.id })
    }
  }
  const byTitle = new Map<string, number>()
  for (const d of banks) {
    const id = namedCard(d.bank!)?.id
    if (id) assert.equal(d.side, cards[id].side, 'Wrong account on ' + d.bank)
    const uid = d.bankUid
    if (!id) assert.equal(uid, undefined, 'Private bank handle exposed')
    else if (!privatePrints.has(id)) assert.ok(uid, 'Missing public bank handle for ' + d.bank)
    assert.equal(d.sourceUid, undefined, 'Duplicate bank handle for ' + d.bank)
    if (d.amount > 0) {
      assert.equal(d.sourceId, id, 'Wrong load source for ' + d.bank)
      if (id) assert.equal(d.source, d.bank, 'Wrong load source for ' + d.bank)
      // Only Side Hustle receives funds on a run started elsewhere.
      // Stim Graft receives them only on the run it starts itself.
      const onRun = id === 'side_hustle'
      const action = typeof d.owner === 'number' && actions.get(d.owner)
      if (action) {
        // A run can also load a card other than the one initiating it.
        if (!(action.run && onRun && id !== action.id)) {
          assert.ok(id && id === action.id && (!action.uid || uid === action.uid), 'Misplaced load of ' + d.bank)
        }
      } else {
        assert.equal(d.owner, 'bank', 'Misplaced load of ' + d.bank)
        if (id && !banks.some(e => e !== d && e.bank === d.bank && e.amount > 0))
          assert.ok(![...actions.values()].some(e => e.id === id || (e.run && onRun)), 'Detached load of ' + d.bank)
      }
    }
    if (uid) {
      const slot = slots.get(uid) ?? { id, delta: 0 }
      assert.ok(!slot.id || slot.id === id, 'Incorrect held balance for ' + d.bank)
      slot.delta -= d.amount
      slots.set(uid, slot)
    } else if (id) byTitle.set(id, (byTitle.get(id) ?? 0) - d.amount)
  }
  for (const { id, delta } of slots.values()) {
    if (!id || !delta) continue
    if (byTitle.has(id)) byTitle.set(id, byTitle.get(id)! + delta)
    else assert.fail('Incorrect held balance for ' + id)
  }
  for (const [id, delta] of byTitle) assert.equal(delta, 0, 'Incorrect held balance for ' + id)
}

// Check the ledger against the transcript without using any UI placement.
// Only consecutive frames have a reliable lower bound on new captions.
export function checkPool(view: View, parent: (at: number) => StructuredLog | undefined, previous?: View) {
  const changes = view.resources ?? []
  const owners = new Map<number, ResourceChange>()
  let last = 0
  for (const d of changes) {
    if (d.kind !== 'credits' || d.reason) continue
    if (typeof d.owner !== 'number') {
      // A private ability can change a balance without revealing its name.
      assert.ok(d.owner === 'unannounced' && !d.sourceUid && !d.identity, 'Unowned pool change from ' + d.source)
      continue
    }
    assert.ok(d.owner > last, 'Duplicate or reordered gain or loss from ' + d.source)
    assert.ok(!previous || d.owner > previous.logCount!, 'Pool change on a prior decision')
    last = d.owner
    owners.set(d.owner, d)
    const line = parent(d.owner)
    if (!line) continue
    const caption = poolCaption(line)
    const error = 'Incorrect pool change on ' + line.raw
    assert.ok(caption && caption.side === d.side && d.amount !== 0 && caption.positive === (d.amount > 0), error)
    assert.deepEqual(caption.amount, credits(Math.abs(d.amount)), error)
    if (caption.system) {
      assert.ok(typeof caption.source === 'object', error)
      if (caption.source.key === '@card') {
        const system = heistCards.find(c => c.title === d.source && c.id.startsWith(d.side === 'corp' ? 'heist_upgrade_' : 'heist_hardware_'))
        assert.ok(system, error)
        assert.equal(line.side, d.side, error)
        assert.deepEqual(caption.source, card(system), error)
      } else assert.deepEqual(caption.source, msg(d.source), error)
      assert.equal(d.sourceId, undefined, error)
      assert.deepEqual(d.sourceMessage, msg(d.source), error)
    } else {
      assert.equal(line.side, d.side, error)
      assert.equal(line.kind, 'economy', error)
      if (caption.source) {
        const design = d.sourceId && cards[d.sourceId]
        assert.ok(design && (design.title === d.source || design.faces.some(face => face.title === d.source)), error)
        assert.deepEqual(caption.source, d.sourceMessage, error)
        assert.deepEqual(d.sourceMessage, caption.source, error)
      } else {
        assert.equal(d.amount, 1, error)
        assert.equal(d.source, 'Gain credit', error)
        assert.deepEqual(d.sourceMessage, msg(d.source), error)
        assert.equal(d.sourceId, undefined, error)
      }
    }
  }

  if (previous) {
    const added = newLogMessages(previous, view)
    for (const [i, line] of added.entries()) {
      if (poolCaption(line)) assert.ok(owners.has(view.logCount! - added.length + i + 1), 'Missing pool change on ' + line.raw)
    }
  }

  // A withdrawal can occur on either side of its gain in the ledger.
  // Clearing a departing card or paying from it is not a withdrawal.
  let lastWithdrawal = 0
  for (const d of changes) {
    const gain = typeof d.owner === 'number' && owners.get(d.owner)
    if (d.reason && gain) assert.fail('Payment or expiry attached to a pool change from ' + gain.source)
    if (d.kind !== 'storedCredits' || d.reason || d.amount >= 0) continue
    const uid = resourceBank(d)
    const trash = uid && (previous ? boardEvents(previous, view) : view.events)?.find(e => e.kind === 'trash' && e.uid === uid)
    // Cashing out can trash a loaded bank before paying its balance. A
    // withdrawal that empties the bank precedes its trash instead.
    if (trash && d.owner === trash.at) {
      assert.ok(![...owners.entries()].some(([at, g]) => at < trash.at && g.sourceUid === uid &&
        g.amount === -d.amount && !changes.some(e => e.owner === at && e.kind === 'storedCredits')),
      'Orphaned withdrawal from ' + d.source)
      continue
    }
    if (trash && gain) assert.ok(Number(d.owner) < trash.at, 'Misplaced bank clearance for ' + d.bank)
    if (!gain) {
      assert.ok(!uid || ![...owners.values()].some(g => g.sourceUid === uid && g.amount === -d.amount),
        'Orphaned withdrawal from ' + d.source)
      if (uid) assert.ok(!trash && (d.owner === 'bank' || d.owner === 'movement'), 'Misplaced bank clearance for ' + d.bank)
      continue
    }
    assert.ok(typeof d.owner === 'number' && d.owner > lastWithdrawal && gain.amount === -d.amount && gain.side === d.side &&
      gain.sourceUid && gain.sourceUid === uid && gain.sourceId === d.sourceId &&
      gain.source === d.source && d.bank === d.source, 'Mismatched payout from ' + d.source)
    lastWithdrawal = d.owner
  }
  if (previous) checkBanks(previous, view, parent)
}
