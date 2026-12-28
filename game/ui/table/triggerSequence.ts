import type { Action } from '../../types.ts'

// A source can offer several instructions. Only the source-local parts
// supplied by the rules can pair repeated entries with their signed keys.
// An older board lacking that distinction still allows individual plays.
export function triggerSequence(actions: readonly Action[], cards: readonly string[]) {
  if (!actions.length || actions.length !== cards.length || new Set(actions.map(a => a.key)).size !== actions.length) return
  const sources = new Map<string, Action[]>()
  for (const action of actions) {
    if (!action.card) return
    const group = sources.get(action.card)
    if (group) group.push(action)
    else sources.set(action.card, [action])
  }
  for (const group of sources.values()) {
    if (group.length < 2) continue
    group.sort((a, b) => (a.triggerPart ?? -1) - (b.triggerPart ?? -1))
    if (group.some((a, part) => a.triggerPart !== part)) return
  }
  const sequence: string[] = []
  for (const uid of cards) {
    const action = sources.get(uid)?.shift()
    if (!action) return
    sequence.push(action.key)
  }
  return sequence
}

// Collection follows the player's draft. Compact menus have no order
// controls, so use each public source's actual location on the board.
export function triggerPayouts<T extends { a: Action }>(rows: T[], locations?: Iterable<string>) {
  const payouts = rows.filter(row => row.a.triggerIncome)
  if (payouts.length < 2 || !locations) return payouts
  const byCard = new Map(payouts.map(row => [row.a.card, row]))
  if (byCard.size !== payouts.length) return []
  const placed: T[] = []
  for (const uid of locations) {
    const row = byCard.get(uid)
    if (row) placed.push(row)
  }
  return placed.length === payouts.length ? placed : []
}
