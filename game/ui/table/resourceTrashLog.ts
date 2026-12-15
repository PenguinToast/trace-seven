import { trashFromHQ, trashResourceCredits, trashResourcePayment } from '../../engine/actionTerms.ts'
import * as L from '../../engine/logMessages.ts'
import { cardReference, labeled } from '../../engine/messages.ts'
import { stableJSON } from '../../stableJSON.ts'
import type { Face } from '../../types.ts'
import type { ChangeRow } from './changeSummary.ts'
import { quotedPayments } from './logPrice.ts'
import type { Receipt } from './logReceipts.ts'

const hiddenTrash = stableJSON(L.event(L.msg('Trashed a facedown card'), L.text('From {server}', { server: L.msg('HQ') })))

// Only the payer's own receipt can identify a facedown card. Keep an
// unfamiliar consequence on its original line instead of discarding it.
function privateCard(row: ChangeRow, index: number): Face | undefined {
  const card = row.labelMessage?.args?.[0]
  if (typeof card !== 'object' || card.key !== '@card' || typeof card.args?.[0] !== 'string') return
  const expected = { side: 'corp', ...labeled(L.msg('Trashed {0}', card)), deltas: [], logAt: row.logAt }
  if (stableJSON(row) !== stableJSON(expected)) return
  const ref = cardReference(card) ?? L.namedCard(card.args[0])
  if (ref?.id) return { uid: 'hq-' + index, id: ref.id, face: ref.face }
}

// Fold only a complete, uninterrupted sequence in this viewer's log.
// Ordinals, separate decisions and animations remain in the recording.
export function resourceTrashLog(lines: L.StructuredLog[], index: number, receipts: Map<number, Receipt[]>) {
  const header = lines[index]
  if (header?.kind !== 'economy' || header.side !== 'corp' || header.message.key !== '@join') return
  const { 0: cost, 1: card, 2: extra } = header.message.args ?? {}
  if (typeof cost !== 'object' || cost.key !== trashResourcePayment.key || typeof card !== 'object' || card.key !== '@card') return
  const hq = typeof extra === 'object' ? extra.args?.[0] : 0
  if (typeof hq !== 'number' || !Number.isSafeInteger(hq) || hq < 0 ||
      stableJSON(header) !== stableJSON(L.line('corp', 'economy', trashResourcePayment, card, hq > 0 && trashFromHQ(hq)))) return

  const payment = receipts.get(index + 1) ?? []
  if (payment.length > 1 || payment[0]?.standalone || payment[0]?.cascades?.length) return
  const rows = payment[0]?.rows ?? []
  const kept = quotedPayments(rows, 'corp', trashResourceCredits, header.message, 'Trash resource')
  const receipt = kept.length ? { ...payment[0], rows: kept } : undefined
  const charges = [L.amount('clicks', cost.args!.clicks as L.Message), L.amount('credits', cost.args!.credits as L.Message)]
  if (hq) charges.push(L.msg(hq === 1 ? 'Trash {0} card from HQ' : 'Trash {0} cards from HQ', hq))
  const pending = { action: L.text('Corp pays to trash {card}', { card }), cost: L.join(charges, ' + '), hq, through: index, receipt }
  const through = index + hq + 1
  if (through >= lines.length || receipts.has(through + 1) ||
      stableJSON(lines[through]) !== stableJSON(L.event(L.text('Trashed {card}', { card })))) return pending

  const faces: Face[] = []
  let step = payment[0]?.step
  for (let i = index + 1; i < through; i++) {
    if (stableJSON(lines[i]) !== hiddenTrash) return pending
    const details = receipts.get(i + 1)
    if (!details) continue
    const [detail] = details
    if (details.length !== 1 || detail.standalone || detail.cascades?.length || detail.rows.length !== 1) return pending
    const face = privateCard(detail.rows[0], i)
    if (!face) return pending
    faces.push(face)
    step ??= detail.step
  }
  const complete = { ...pending, action: L.text('Corp trashes {card}', { card }), through }
  if (!faces.length) return complete
  const lost: ChangeRow = { privateCost: true, side: 'corp', ...labeled(L.msg('Trashed from HQ')), faces, deltas: [] }
  return { ...complete, receipt: { standalone: false, step, rows: [...kept, lost] } }
}
