import { hqRequirement } from '../../engine/actionTerms.ts'
import { cards } from '../../catalog.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { cardMention, creditMessage, joinMessages, labeled, msg, type Message } from '../../engine/messages.ts'
import type { BoardDetail, Side } from '../../types.ts'
import type { ChangeRow } from './changeSummary.ts'
import type { Receipt } from './logReceipts.ts'

type CostShare = { source: Message; value: Message }
type CostTable = { heading: Message; unit: Message; shares: CostShare[] }
export type LogPrice = { paid: number; total?: Message; tables: CostTable[]; additional?: Message }

// Hide a debit only when the price and its source already appear on
// this action. Keep other funding, movements and effects in ledger order.
export function quotedPayments(rows: ChangeRow[], side: Side, paid: number, caption: Message, basic?: string) {
  const payments = rows.filter(r => r.side === side && r.deltas.some(d => d.reason === 'paid'))
  if (payments.length !== 1) return rows
  const row = payments[0], [d] = row.deltas
  if (row.deltas.length !== 1 || d.kind !== 'credits' || d.amount !== -paid || !row.logAt || d.owner !== row.logAt ||
      d.bank || d.fundingEvent !== undefined || d.fundingAt !== undefined || d.activation || d.side !== side) return rows
  if (!d.sourceMessage || !sameJSON(row.labelMessage, d.sourceMessage)) return rows
  const card = d.sourceId && cards[d.sourceId]
  if (!(card ? cardMention(caption, card) : basic && d.sourceMessage?.key === basic)) return rows
  const { side: _side, logAt, label, labelMessage, deltas, ...effects } = row
  return Object.values(effects).some(value => value !== undefined)
    ? rows.map(r => r === row ? { ...r, deltas: [] } : r)
    : rows.filter(r => r !== row)
}

export function pricedReceipt(receipt: Receipt, caption: Message): Receipt {
  const row = receipt.rows.find(r => r.price)
  if (!row?.price) return receipt
  const { paid, total } = row.price
  if (!total) {
    // An unchanged price can be in the headline (e.g. a rez with an
    // additional cost). Never hide the only visible credit amount.
    const action = caption.key === '@join' ? caption.args?.[0] : caption
    const credits = typeof action === 'object' && action.args?.credits
    if (typeof credits !== 'object' || credits.key !== creditMessage(paid).key || credits.args?.n !== paid) return receipt
  }
  return { ...receipt, rows: quotedPayments(receipt.rows, row.side, paid, caption) }
}

// A non-credit cost can provide named requirements through the existing
// extra message. Other costs (forfeit, derez, etc.) keep their linked text.
function hqRequirements(extra: Message): CostTable | undefined {
  const clauses = extra.key === '@join'
    ? Object.values(extra.args!).filter(v => typeof v === 'object') : [extra]
  const shares: CostShare[] = []
  for (const { key, args } of clauses) {
    if (typeof args?.source !== 'object' || typeof args.n !== 'number' || key !== hqRequirement(args.n, args.source).key) return
    shares.push({ source: args.source, value: msg('{0}', args.n) })
  }
  if (shares.length) return { heading: msg('Required by'), unit: msg('HQ cards'), shares }
}

// The display and searchable transcript share the recorded amounts.
// Funding accounts are separate ledger entries, never price modifiers.
export function logPrice({ base, paid, parts, extra }: Extract<BoardDetail, { kind: 'price' }>) {
  const price: LogPrice = { paid, tables: [] }
  const labels: Message[] = []
  if (parts.length) {
    const total = creditMessage(paid)
    price.total = base === paid ? total : joinMessages([creditMessage(base), total], ' → ')
    labels.push(joinMessages([msg('Cost'), price.total], ' '))
    const shares = parts.map(({ label: source, amount }) => {
      const value = msg('{0}₡', (amount > 0 ? '+' : '−') + Math.abs(amount))
      labels.push(joinMessages([source, value], ' '))
      return { source, value }
    })
    price.tables.push({ heading: msg('Adjusted by'), unit: msg('Credits'), shares })
  }
  if (extra) {
    labels.push(extra)
    const requirements = hqRequirements(extra)
    if (requirements) price.tables.push(requirements)
    else price.additional = extra
  }
  return { ...labeled(joinMessages(labels)), price }
}
