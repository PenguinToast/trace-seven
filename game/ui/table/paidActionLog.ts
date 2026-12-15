import { basicSources, trashFromHQ, trashResourcePayment } from '../../engine/actionTerms.ts'
import * as L from '../../engine/logMessages.ts'
import { labeled } from '../../engine/messages.ts'
import type { Face } from '../../types.ts'
import type { ChangeRow } from './changeSummary.ts'
import { quotedPayments } from './logPrice.ts'
import type { Receipt } from './logReceipts.ts'

// Only the public action wording and unit depend on the kind of payment.
// Its later movements are attached by the ledger, never by title or order.
export function paidActionTerms(header: L.StructuredLog) {
  if (header.kind !== 'economy' || header.side !== 'corp' || header.message.key !== '@join') return
  const { 0: spend, 1: card, 2: extra, 3: other } = header.message.args ?? {}
  if (typeof spend !== 'object' || spend.key !== trashResourcePayment.key ||
      typeof card !== 'object' || card.key !== '@card' || other !== undefined) return
  const { clicks, credits } = spend.args ?? {}
  if (typeof clicks !== 'object' || typeof credits !== 'object' || typeof credits.args?.n !== 'number') return
  const count = extra === undefined ? 0
    : typeof extra === 'object' && extra.key === trashFromHQ(1).key ? extra.args?.[0] : undefined
  if (typeof count !== 'number' || !Number.isSafeInteger(count) || count < 0) return
  const charges = [L.amount('clicks', clicks), L.amount('credits', credits)]
  if (count) charges.push(L.msg(count === 1 ? 'Trash {0} card from HQ' : 'Trash {0} cards from HQ', count))
  return {
    costZone: 'hand', target: card, targetSide: 'runner',
    side: header.side, basic: basicSources['trash-resource'], paid: credits.args.n, count,
    pending: L.text('Corp pays to trash {card}', { card }), complete: L.text('Corp trashes {card}', { card }),
    cost: L.join(charges, ' + '), privateLabel: L.msg('Trashed from HQ'),
  }
}

// Take only this action's direct costs and result. If the window is
// incomplete or a child owns further effects, keep its original receipt.
export function paidActionLog(header: L.StructuredLog, index: number, receipts: Map<number, Receipt[]>) {
  const plan = paidActionTerms(header)
  if (!plan) return
  const payments = receipts.get(index + 1) ?? []
  if (payments.length > 1 || payments[0]?.standalone || payments[0]?.cascades?.length) return
  const [payment] = payments
  const kept = quotedPayments(payment?.rows ?? [], plan.side, plan.paid, header.message, plan.basic)
  const pending = { action: plan.pending, cost: plan.cost, children: [] as number[],
    receipt: kept.length ? { ...payment, rows: kept } : undefined }
  const moves = payment?.movements
  if (!moves || moves.length !== plan.count + 1 || moves.filter(m => m.row.movement?.role === 'result').length !== 1)
    return pending

  const faces: Face[] = []
  for (const { offset, row } of moves) {
    if (receipts.get(index + offset + 1)?.some(r => r.standalone || r.cascades?.length || r.rows.some(other => other !== row)))
      return pending
    const { role, card } = row.movement!
    if (role === 'cost' && card) faces.push(card)
  }
  const children = moves.map(m => index + m.offset)
  const complete = { ...pending, action: plan.complete, children }
  if (!faces.length) return complete
  const lost: ChangeRow = { privateCost: true, side: plan.side, ...labeled(plan.privateLabel), faces, deltas: [] }
  return { ...complete, receipt: { ...payment, rows: [...kept, lost] } }
}
