import type { Game, Piece } from '../../api.ts'
import * as L from '../../logMessages.ts'
import { publicCard } from '../../projection.ts'

type Counter = 'power' | 'virus' | 'agenda'

// Record the change where it happens. A later trigger can spend those
// counters or trash the card before either player sees the next board.
export function addCounters(g: Game, target: Piece, type: Counter, amount = 1, source = target) {
  const before = target.counters[type] || 0
  if (target.zone === 'discard') return before
  const total = Math.max(0, before + amount)
  target.counters[type] = total
  if (before === total || !publicCard(target)) return total
  const counter = L.counter(Math.abs(total - before), type)
  const detail = { kind: 'counter', uid: target.uid, counter: type, amount: total - before } as const
  if (target !== source && publicCard(source) && total > before) {
    const card = L.card(target)
    g.logBoard(detail, L.source(source, L.text(source.owner === 'runner'
      ? 'Runner places {counter} on {card}' : 'Corp places {counter} on {card}', { counter, card })), source)
  } else {
    const change = L.msg(total > before ? '+{0}' : '−{0}', counter)
    g.logBoard(detail, L.source(target, L.text('{counter} ({n} total)', { counter: change, n: total })),
      source !== target ? source : g.effectSource ?? target)
  }
  return total
}

export function setCounters(g: Game, target: Piece, type: Counter, total: number) {
  return addCounters(g, target, type, total - (target.counters[type] || 0))
}
