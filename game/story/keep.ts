import type { Face } from '../types.ts'

// Lesson goals name a card. Players choose which physical copy to keep.
export function missingKeeps(hand: Face[], marked: readonly string[], keep: readonly string[]) {
  return keep.filter(id => !hand.some(f => f.id === id && !marked.includes(f.uid)))
}
