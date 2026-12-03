import { cards } from '../../catalog.ts'
import { rigCopies } from '../../decisionLabels.ts'
import type { Action, Face, View } from '../../types.ts'
import { cardStats } from '../cards/cardStats.ts'
import { extraPile, extraPiles } from './piles.ts'

export { rigCopies }

type Spot = { face: Face; zone: string; onBoard: boolean; copy?: number }

// The active reaction can be an identity even when the focused card is
// its target (for example, Nuvem looking at the top of R&D). An ordering
// menu can instead have a suspended parent. It has no single active source.
export function identityChoice(v: View) {
  if (v.phase !== 'choice' || !v.prompt || v.reaction?.ordering || v.funding || v.traceBid || v.psiBid || v.incomingDamage) return
  const id = v.reaction?.source ?? v.focus?.id
  if (!id) return
  const card = cards[id]
  if (card?.type !== 'identity') return
  const source = v[card.side].identity
  if (source.id === id) return source
}

// A nested play can leave more than one operation resolving. Only use the
// pile as context when it identifies a single, already visible card.
export function resolvingCard(v: View) {
  const resolving = v[v.side].other.filter(f => f.otherZone === 'resolving')
  return resolving.length === 1 && resolving[0].id ? resolving[0] : undefined
}

// A mixed choice may also offer revealing a card already in Archives.
export function isTrashPick(v: View, a: Action) {
  return a.pickPurpose === 'replace' || (a.pickPurpose === 'trash' &&
    !v.corp.discard.some(f => f.uid === a.card) && !v.runner.discard.some(f => f.uid === a.card))
}

// Some purposes cover several outcomes (e.g. recovery to hand or deck).
// Leave those to the effect prompt instead of guessing from a card name.
export function pickVerb(v: View, a: Action) {
  if (a.pickVerb) return a.pickVerb + (a.pickGain != null ? ' +' + a.pickGain + '₡' : '')
  if (isTrashPick(v, a)) return 'Trash'
  switch (a.pickPurpose) {
    case 'access': return 'Access'
    case 'playOperation': return 'Play'
    case 'install': return a.id && cards[a.id]?.type === 'operation' ? 'Play' : 'Install'
    case 'markIce': return 'Mark'
    case 'hostOnIce': return 'Host here'
    case 'host': return 'Host'
    case 'advance': return 'Place here'
    case 'derez': return 'Derez'
  }
}

export function pickCompletion(v: View, a: Action) {
  if (a.mode !== 'decline') return
  if (a.pickPurpose === 'replace') return 'Continue install'
  if (v.pickGroup && a.label === 'Decline') return v.pickGroup.commit + ' ' + (v.pickProgress?.picked.length || 'none')
  if (v.pickProgress?.picked.length && a.label === 'Decline') return 'Done'
}

// Use only the acting player's projection, including for the names of hosts.
export function cardLocations(v: View) {
  const locations = new Map<string, Spot>()
  const add = (face: Face, zone: string, onBoard = false, copy?: number) => {
    locations.set(face.uid, { face, zone, onBoard, copy })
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
    p.other.forEach(f => add(f, extraPiles[extraPile(f)].title))
    add(p.identity, 'Identity')
  }
  const copies = rigCopies(v.rig)
  v.rig.forEach(f => {
    const copy = copies.get(f.uid)
    add(f, copy ? 'Rig · #' + copy : 'Rig', true, copy)
  })
  for (const s of v.servers) {
    s.root.forEach((f, i) => add(f, s.label + ' · root ' + (i + 1), true))
    s.ice.forEach((f, i) => add(f, s.label + ' · ice ' + (i + 1), true))
  }
  return locations
}

// Number visible copies in board order, including empty ones. Numbering
// only cards that can pay now would change their labels as credits drain.
export function fundingName(v: View, uid: string, places = cardLocations(v)) {
  const spot = places.get(uid)
  if (!spot?.face.id) return
  const name = spot.face.title || cards[spot.face.id]?.title
  if (!name || !spot.onBoard) return name
  if (spot.copy) return name + ' #' + spot.copy
  const copies = [...places.values()].filter(other => other.onBoard && other.face.id === spot.face.id &&
    !v[v.side].hand.includes(other.face))
  if (copies.length < 2 || !copies.includes(spot)) return name
  return copies.some(other => other !== spot && other.zone === spot.zone)
    ? name + ' #' + (copies.indexOf(spot) + 1) : name + ' · ' + spot.zone
}

// Only the deciding seat can see explicitly granted positions. Never
// infer them from the order in which a search offers eligible cards.
export function choiceLabels(v: View, actions: Action[]) {
  const labels = new Map<Action, string>()
  const groups = new Map<string, Action[]>()
  for (const a of actions) {
    if (a.deckPosition) {
      labels.set(a, a.deckPosition === 1 ? 'Currently on top' : 'Currently #' + a.deckPosition)
      continue
    }
    const group = groups.get(a.label)
    if (group) group.push(a)
    else groups.set(a.label, [a])
  }
  let locations: Map<string, Spot> | undefined
  for (const group of groups.values()) {
    if (group.length < 2) continue
    if (group.every(a => a.subIndex !== undefined)) {
      for (const a of group) labels.set(a, 'Subroutine ' + (a.subIndex! + 1))
      continue
    }
    const details = group.map(a => {
      const uid = a.card ?? a.accessUid
      const spot = uid && (locations ??= cardLocations(v)).get(uid)
      if (!spot) return ''
      const stats = cardStats(spot.face).map((s) => s.description)
      if (a.accessUid) return stats.length ? 'Has ' + stats.join(', ') : ''
      return [spot.zone, ...stats].join(' · ')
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

export function pickedCards(v: View): { name: string; id?: string }[] {
  const progress = v.pickProgress
  const prints = progress?.orderedPrints
  if (prints) return prints.map(id => ({ id, name: cards[id]?.title ?? id }))
  if (!progress?.picked.length) return []
  const places = cardLocations(v)
  return progress.picked.map(uid => {
    const spot = places.get(uid)
    const id = spot?.face.id
    return { id, name: (id && cards[id]?.title) || spot?.zone || 'Facedown' }
  })
}
