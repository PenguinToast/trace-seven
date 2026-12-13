import type { Face, Side, View } from '../../types.ts'

export const discardName = (side: Side) => side === 'corp' ? 'Archives' : 'Heap'

export function discardPile(v: View, side: Side) {
  return { title: discardName(side), discard: side, faces: v[side].discard }
}

export type PileZone = 'hand' | 'deck' | 'discard' | 'score' | 'aside'

export function pileName(side: Side, destination: PileZone) {
  if (destination === 'discard') return discardName(side)
  if (destination === 'score') return 'Score area'
  if (destination === 'aside') return 'Set aside'
  if (destination === 'hand') return side === 'corp' ? 'HQ' : 'Grip'
  return side === 'corp' ? 'R&D' : 'Stack'
}

export const extraPiles = {
  removed: {
    title: 'Removed from game', short: 'Removed', icon: 'removed',
    help: 'These cards have left the game. Effects that use the discard pile can’t retrieve them.',
  },
  resolving: {
    title: 'Resolving', short: 'Resolving', icon: 'resolving',
    help: 'These events and operations have not finished resolving. Open the pile to read them.',
  },
  aside: {
    title: 'Set aside', short: 'Set aside', icon: 'hand',
    help: 'An effect has put these cards aside. Follow that effect to see where they go next.',
  },
  other: {
    title: 'Other cards', short: 'Other', icon: 'hand',
    help: 'Inspect these cards outside the main piles.',
  },
} as const

// Older recordings don't distinguish permanent removal from a card
// set aside. Keep their original pile until the destination is known.
export const extraPile = (face: Face) => face.otherZone ?? 'other'
