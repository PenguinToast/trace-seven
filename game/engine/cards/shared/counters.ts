import { registry, type Game, type Piece } from '../../api.ts'
import * as L from '../../logMessages.ts'
import { publicCard } from '../../projection.ts'

type Counter = 'power' | 'virus' | 'agenda' | 'advancement'

// Record the change where it happens. A later trigger can spend those
// counters or trash the card before either player sees the next board.
export function addCounters(g: Game, target: Piece, type: Counter, amount = 1, source = target) {
  const before = target.counters[type] || 0
  if (target.zone === 'discard') return before
  const total = Math.max(0, before + amount)
  const crossing = g.trackPointCounters(target)
  target.counters[type] = total
  if (type === 'virus' && total > before) g.noteVirus(target)
  if (before === total) return total
  const face = publicCard(target) ? target : undefined
  if (!face && target.zone !== 'installed') return total
  const detail = { kind: 'counter', uid: target.uid, counter: type, amount: total - before } as const
  let entry
  if (target !== source && publicCard(source) && total > before) {
    const counter = L.counter(total - before, type)
    const card = face ? L.card(face) : L.msg('a facedown card')
    entry = g.logBoard(detail, L.source(source, L.text(source.owner === 'runner'
      ? 'Runner places {counter} on {card}' : 'Corp places {counter} on {card}', { counter, card })), source)
  } else {
    entry = g.logBoard(detail, L.counterBalance(face, type, total - before, total),
      source !== target ? source : g.effectSource ?? target)
  }
  crossing?.(entry)
  return total
}

// Spending a counter is distinct from removing or resetting it.
export function spentAgenda(g: Game, amount = 1) {
  for (const p of g.activeCards('corp')) {
    const income = registry[p.id].agendaCounterIncome
    if (income) g.gain('corp', amount * income, p)
  }
}

export function setCounters(g: Game, target: Piece, type: Counter, total: number) {
  return addCounters(g, target, type, total - (target.counters[type] || 0))
}
