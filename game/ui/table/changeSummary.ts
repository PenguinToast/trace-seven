import type { ResourceChange, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { boardChanges } from './boardChanges.ts'

export type ChangeRow = { side: Side; label: string; deltas: ResourceChange[] }
export type ChangeStep = { step: number; turn: number; rows: ChangeRow[] }

// Consecutive payments can share a line, but never net gains against
// losses, or card balances against the pool. Keep the engine's order.
function resourceRows(previous: View | undefined, current: View) {
  const receipts = current.resources ?? []
  const missing: ResourceChange[] = []
  if (previous) {
    // An old recording or a reconnect can skip receipts. Show only the
    // unaccounted-for difference, never attribute it to the last action.
    for (const side of sides) {
      for (const kind of ['credits', 'tags'] as const) {
        const change = (current[side][kind] ?? 0) - (previous[side][kind] ?? 0)
        const recorded = receipts.reduce((sum, r) => sum + (r.side === side && r.kind === kind ? r.amount : 0), 0)
        if (change !== recorded) missing.push({ side, kind, amount: change - recorded, source: 'Balance change' })
      }
    }
  }
  const rows: ChangeRow[] = []
  for (const r of [...missing, ...receipts]) {
    let row = rows.at(-1)
    if (!row || row.side !== r.side || row.label !== r.source) {
      row = { side: r.side, label: r.source, deltas: [] }
      rows.push(row)
    }
    const last = row.deltas.at(-1)
    if (last?.kind === r.kind && last.bank === r.bank && Math.sign(last.amount) === Math.sign(r.amount))
      last.amount += r.amount
    else row.deltas.push({ ...r })
  }
  return rows
}

export function summarizeChanges(previous: View | undefined, current: View) {
  const targets = previous ? boardChanges(previous, current) : []
  const rows = resourceRows(previous, current)
  for (const { side, label } of targets) {
    if (!label) continue
    // A paid play already has its own line. Keep other effects of that card.
    if (rows.some(r => r.side === side && r.deltas.length && label === 'Plays ' + r.label)) continue
    rows.push({ side, label, deltas: [] })
  }
  return { rows, targets }
}

export function signedResource({ kind, amount, bank }: ResourceChange, compact = false) {
  const value = (amount > 0 ? '+' : '−') + Math.abs(amount)
  if (kind === 'tags') return value + (Math.abs(amount) === 1 ? ' tag' : ' tags')
  const unit = compact ? '₡' : Math.abs(amount) === 1 ? ' credit' : ' credits'
  if (kind === 'storedCredits') return value + unit + (compact ? ' held' : ' on ' + bank)
  if (kind === 'runCredits') return value + unit + (compact ? ' run' : ' for this run')
  return value + unit
}

// A payment can span several accounts before taking or removing a tag.
export function compactDeltas({ deltas }: ChangeRow) {
  if (deltas.length <= 2) return deltas
  const tag = deltas.findIndex(d => d.kind === 'tags')
  return [deltas[0], deltas[Math.max(tag, 1)]]
}

export function describeChange(row: ChangeRow) {
  return [row.label, ...row.deltas.map(d => signedResource(d))].join(' · ')
}

// A draw or a run step shouldn't immediately bury the most recent
// payment. Prefer tags in a burst, then payments, then visible outcomes.
export function seatSummary(history: ChangeStep[], side: Side) {
  const recent = history.flatMap(({ step, rows }) =>
    rows.flatMap((row, index) => row.side === side ? [{ step, index, row }] : []))
  if (!recent.length) return { visible: [], extra: 0 }
  const latest = recent.filter(r => r.step === recent[0].step)
  const named = latest.filter(r => r.row.label !== 'Balance change')
  const primary = named.find(r => r.row.deltas.some(d => d.kind === 'tags')) ?? named[0] ?? latest[0]
  const rest = recent.filter(r => r !== primary)
  const second = rest.find(r => r.row.label !== 'Balance change' && r.row.deltas.length && (!primary.row.deltas.length || r.step === primary.step))
    ?? rest[0]
  const visible = second ? [primary, second] : [primary]
  return { visible, extra: latest.filter(r => !visible.includes(r)).length }
}
