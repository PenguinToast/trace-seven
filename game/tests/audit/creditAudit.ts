import assert from 'node:assert/strict'
import { card, credits, msg, namedCard, type StructuredLog } from '../../engine/logMessages.ts'
import { newLogMessages } from '../../logEvents.ts'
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

function held(view: View, id: string, uid?: string) {
  function balance(total: number, face: Face): number {
    const matches = face.id === id && (!uid || face.uid === uid)
    return total + (matches ? face.counters?.credit ?? 0 : 0) + (face.hosted?.reduce(balance, 0) ?? 0)
  }
  return view.servers.reduce((n, s) => s.root.reduce(balance, s.ice.reduce(balance, n)), view.rig.reduce(balance, 0))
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
      assert.deepEqual(caption.source, caption.source.key === '@card' ? card(d.source) : msg(d.source), error)
      assert.equal(d.sourceId, undefined, error)
      assert.deepEqual(d.sourceMessage, msg(d.source), error)
    } else {
      assert.equal(line.side, d.side, error)
      assert.equal(line.kind, 'economy', error)
      if (caption.source) {
        assert.deepEqual(caption.source, card(d.source), error)
        assert.deepEqual(d.sourceMessage, caption.source, error)
        assert.ok(d.sourceId && namedCard(d.source)?.id === d.sourceId, error)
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
    if (!gain) {
      assert.ok(!d.sourceUid || ![...owners.values()].some(g => g.sourceUid === d.sourceUid && g.amount === -d.amount),
        'Orphaned withdrawal from ' + d.source)
      continue
    }
    assert.ok(typeof d.owner === 'number' && d.owner > lastWithdrawal && gain.amount === -d.amount && gain.side === d.side &&
      gain.sourceUid && gain.sourceUid === d.sourceUid && gain.sourceId === d.sourceId &&
      gain.source === d.source && d.bank === d.source, 'Mismatched payout from ' + d.source)
    lastWithdrawal = d.owner
  }
  // A missing debit would leave no entry to inspect. Reconcile each
  // visible copy, or the title total when deposits lack a copy handle.
  if (previous) for (const d of owners.values()) {
    if (!d.sourceUid || !d.sourceId) continue
    const bank = changes.filter(e => e.kind === 'storedCredits' && e.bank === d.source)
    const uid = bank.every(e => e.bankUid || e.sourceUid) ? d.sourceUid : undefined
    const recorded = bank.reduce((n, e) => n + (!uid || (e.bankUid ?? e.sourceUid) === uid ? e.amount : 0), 0)
    assert.equal(held(view, d.sourceId, uid) - held(previous, d.sourceId, uid), recorded, 'Incorrect held balance for ' + d.source)
  }
}
