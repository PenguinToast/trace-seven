import type { Face, View } from '../types.ts'

// The seat view nests installed cards under their host. A stored card
// occupies the same space in the view but has no active text or cost.
export function visitRig(v: View, visit: (card: Face, ice?: Face) => void) {
  function installed(f: Face, ice?: Face) {
    if (f.hostedState === 'held') return
    visit(f, ice)
    for (const child of f.hosted ?? [])
      if (child.hostedState === 'installed') installed(child)
  }
  for (const f of v.rig) installed(f)
  for (const s of v.servers)
    for (const ice of s.ice)
      for (const f of ice.hosted ?? []) installed(f, ice)
}

// Only an installed copy can supply a breaker, a run ability or a
// replacement. Card locations also include stored cards and private zones.
export function findRig(v: View, match: (card: Face) => boolean): Face | undefined {
  let found: Face | undefined
  visitRig(v, card => { if (!found && match(card)) found = card })
  return found
}

export function rigCard(v: View, uid?: string) {
  return uid ? findRig(v, card => card.uid === uid) : undefined
}
