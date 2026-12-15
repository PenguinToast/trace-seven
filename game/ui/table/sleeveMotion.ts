import { dealSeed, shuffler } from '../../heist/deal.ts'

// A hidden hand has no public card order. Choose among the painted backs
// once per move, then use the complementary indices for the closing fan.
// An overflow tile has no artwork. Extra sleeves uncovered from it enter
// after the survivors, separately from cards arriving from another pile.
export function planSleeves(painted: number, before: number, after: number, draws: number, returns: number, key: string) {
  const order = Array.from({ length: painted }, (_, i) => i)
  const incoming = Math.min(after, draws + returns)
  const lost = Math.min(painted, Math.max(0, before - after + incoming))
  const leaving = lost ? shuffler(dealSeed(key))(order).slice(0, lost) : []
  const removed = new Set(leaving)
  const survivors = order.filter(i => !removed.has(i))
  const middle = Math.floor(survivors.length / 2)
  const slots: (number | 'draw' | 'transfer')[] = survivors.slice(0, middle)
  for (let i = 0; i < incoming; i++) slots.push(i < draws ? 'draw' : 'transfer')
  slots.push(...survivors.slice(middle))
  return { leaving, slots }
}

export type SleevePlan = ReturnType<typeof planSleeves>
