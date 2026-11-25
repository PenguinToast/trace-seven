import { cards } from '../../catalog.ts'
import type { Action, Face, View } from '../../types.ts'

type Spot = { face: Face; zone: string; onBoard: boolean }

// Use only the acting player's projection, including for the names of hosts.
export function cardLocations(v: View) {
  const locations = new Map<string, Spot>()
  const add = (face: Face, zone: string, onBoard = false) => {
    locations.set(face.uid, { face, zone, onBoard })
    if (face.hosted?.length) {
      const host = face.id && (face.title || cards[face.id]?.title)
      for (const child of face.hosted) add(child, zone + (host ? ' · on ' + host : ' · hosted'))
    }
  }
  for (const s of ['corp', 'runner'] as const) {
    const p = v[s]
    p.hand.forEach(f => add(f, s === 'corp' ? 'HQ' : 'Grip', s === v.side))
    p.discard.forEach(f => add(f, s === 'corp' ? 'Archives' : 'Heap'))
    p.scored.forEach(f => add(f, s === 'corp' ? 'Corp score area' : 'Runner score area'))
    p.other.forEach(f => add(f, 'Set aside'))
    add(p.identity, 'Identity')
  }
  v.rig.forEach(f => add(f, 'Rig', true))
  for (const s of v.servers) {
    s.root.forEach((f, i) => add(f, s.label + ' · root ' + (i + 1), true))
    s.ice.forEach((f, i) => add(f, s.label + ' · ice ' + (i + 1), true))
  }
  return locations
}

function breakPositions(v: View, label: string) {
  if (!v.run?.ice || !label.startsWith('↳ ') || !v.prompt?.startsWith('Break a subroutine')) return []
  const ice = v.servers.flatMap(s => s.ice).find(f => f.uid === v.run?.ice)
  return ice?.subs?.flatMap((s, i) =>
    !s.broken && !s.fired && label === '↳ ' + s.label ? [i + 1] : [],
  ) ?? []
}

// Return supplemental text only where the visible options would otherwise collide.
export function choiceLabels(v: View, actions: Action[]) {
  const labels = new Map<Action, string>()
  const groups = new Map<string, Action[]>()
  for (const a of actions) {
    const group = groups.get(a.label)
    if (group) group.push(a)
    else groups.set(a.label, [a])
  }
  let locations: Map<string, Spot> | undefined
  for (const [label, group] of groups) {
    if (group.length < 2) continue
    const positions = breakPositions(v, label)
    // An effect can make only some matching subroutines breakable.
    if (positions.length === group.length) {
      group.forEach((a, i) => labels.set(a, 'Subroutine ' + positions[i]))
      continue
    }
    const details = group.map(a => {
      const spot = a.card && (locations ??= cardLocations(v)).get(a.card)
      if (!spot) return ''
      const counters = Object.entries(spot.face.counters ?? {}).filter(([, n]) => n)
      return [spot.zone, ...counters.map(([name, n]) => n + ' ' + name)].join(' · ')
    })
    group.forEach((a, i) => {
      const detail = details[i]
      // Number the offered options, never positions in a hidden pile.
      const suffix = !detail || details.indexOf(detail) !== details.lastIndexOf(detail) ? 'Option ' + (i + 1) : ''
      labels.set(a, [detail, suffix].filter(Boolean).join(' · '))
    })
  }
  return labels
}
