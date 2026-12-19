import { display } from '../ui/i18n/slots.ts'
import { cards, type Card } from '../catalog.ts'
import { catalogKey, type Translate } from '../engine/messageFormat.ts'
import { centralIds } from '../engine/state.ts'
import {
  hostedCards,
  idOf,
  puzzleHostDepth,
  puzzleInstallLimit,
  puzzlePileLimit,
  puzzleServerLimit,
  removedCopy,
  rigTypes,
  rootTypes,
  type Puzzle,
  type PuzzleSelection,
  type PuzzleZone,
  type Slot,
} from './types.ts'
import { authorCardCounts, puzzleAuthorLimits } from './author.ts'
import { accepts, hostHasRoom, hostRule, isTrojan } from './hosting.ts'
import type { View } from '../types.ts'
import { pilePositions, portableCopy } from './locations.ts'
import { groupedFlags, withGroupedFlags } from './turnHistory.ts'
import { puzzleZone } from './zones.ts'

const piles: Record<string, string> = {
  hq: 'HQ',
  rd: 'R&D',
  archives: 'Archives',
  grip: 'Grip',
  stack: 'Stack',
  heap: 'Heap',
  rig: 'Rig',
}
const fields: Record<string, 'hand' | 'deck' | 'discard' | 'scored' | 'other'> = {
  hq: 'hand',
  grip: 'hand',
  rd: 'deck',
  stack: 'deck',
  heap: 'discard',
  archives: 'discard',
  corpScored: 'scored',
  runnerScored: 'scored',
  corpRemoved: 'other',
  runnerRemoved: 'other',
}
export { idOf }
export const isId = (z: string) => z.endsWith('Id')
export const onTable = (z: string) => z === 'rig' || z.includes('.') || z.includes('/')
export const owner = (z: string) => (/^(runner|grip|heap|stack|rig)/.test(z) ? 'runner' : 'corp')
export const isDeck = (z: string) => z === 'rd' || z === 'stack'

export function siteTitle(site: string, t: Translate) {
  return site.startsWith('remote') ? t('Server {n}', { n: display(site.slice(6)) }) : t(catalogKey(piles[site]))
}
export function zoneTitle(z: string, t: Translate) {
  const [kind, site] = z.split('.')
  if (site) return siteTitle(site, t) + ' · ' + t(kind === 'ice' ? 'Ice' : 'Root')
  const side = t(owner(z) === 'runner' ? 'Runner' : 'Corp')
  if (isId(z)) return side + ' · ' + t('Identity')
  if (z.endsWith('Scored')) return t('{0} score area', { 0: display(side) })
  if (fields[z] === 'other') return t('{0} · Removed from game', { 0: display(side) })
  return t(catalogKey(piles[z]))
}
export function siteNames(p: Puzzle) {
  return [...centralIds, ...(p.servers ?? []).map(s => s.id).filter(id => id.startsWith('remote'))]
}
export function zoneNames(p: Puzzle) {
  return [
    'corpId',
    'runnerId',
    ...Object.keys(piles),
    'corpScored',
    'runnerScored',
    'corpRemoved',
    'runnerRemoved',
    ...siteNames(p).flatMap(id => ['root.' + id, 'ice.' + id]),
  ]
}
// A setup zone can address one host by its position, e.g. ice.hq/2/1
// for the first program on the second ice. Card titles needn't be unique.
export const hostedZone = (zone: string, index: number) => zone + '/' + (index + 1)
export function setupCopy(z: string, index: number) {
  const [base, ...hosts] = z.split('/')
  const [kind, site] = base.split('.')
  const zone = site ? site + '.' + kind : isId(base) ? owner(base) + '.identity'
    : fields[base] === 'scored' || fields[base] === 'other' ? owner(base) + '.' + fields[base] : base
  return portableCopy(zone, [...hosts.map(Number), index + 1])
}
export function hostPosition(z: string) {
  const slash = z.lastIndexOf('/')
  if (slash >= 0) return { zone: z.slice(0, slash), index: Number(z.slice(slash + 1)) - 1 }
}
export function hostOf(p: Puzzle, z: string) {
  const pos = hostPosition(z)
  if (pos) return { ...pos, slot: slots(p, pos.zone)[pos.index] }
}
export function installedZone(p: Puzzle, z: string) {
  const host = hostOf(p, z)
  return host ? !!hostRule(host.slot)?.installed : onTable(z)
}
export function setupSelection(p: Puzzle, z: string) {
  const [base, ...indices] = z.split('/')
  const [zone, server] = base.split('.')
  let pile = slots(p, base)
  const hosts = indices.map(index => {
    const host = pile[+index - 1]
    pile = hostedCards(host)
    return { position: +index, id: idOf(host) }
  })
  return { zone: zone as PuzzleZone, ...(server && { server }), ...(hosts.length && { hosts }) } satisfies PuzzleSelection
}

// Only installed cards can host another card in the starting position.
export function setupZones(p: Puzzle) {
  const zones = zoneNames(p)
  const visit = (z: string, entries: Slot[], depth: number) => {
    if (depth >= puzzleHostDepth) return
    entries.forEach((s, i) => {
      const rule = hostRule(s)
      if (!rule) return
      const next = hostedZone(z, i)
      zones.push(next)
      if (rule.installed) visit(next, hostedCards(s), depth + 1)
    })
  }
  for (const z of zones.filter(onTable)) visit(z, slots(p, z), 0)
  return zones
}
export function slots(p: Puzzle, z: string): Slot[] {
  const host = hostOf(p, z)
  if (host) return hostedCards(host.slot)
  const [name, site] = z.split('.')
  return isId(z) ? [p[owner(z)].identity] : puzzleZone(p, name as PuzzleZone, site)
}

export function locate(p: Puzzle, view: View, uid: string) {
  for (const z of zoneNames(p)) {
    const [name, site] = z.split('.')
    const pile = isId(z) ? [view[owner(z)].identity] : puzzleZone(view, name as PuzzleZone, site)
    for (const { face, path } of pilePositions(pile ?? [])) {
      if (face.uid !== uid) continue
      const zone = [z, ...path.slice(0, -1).map(h => h.position)].join('/')
      return { zone, index: path.at(-1)!.position - 1 }
    }
  }
}
export function nextRemote(p: Puzzle) {
  let n = 1
  while (p.servers?.some(s => s.id === 'remote' + n)) n++
  return 'remote' + n
}

// Hands, decks and the heap store IDs. Archives keeps each copy's orientation.
export function replaceZone(p: Puzzle, z: string, next: Slot[]): Puzzle {
  const host = hostPosition(z)
  if (host) {
    const parent = slots(p, host.zone).slice()
    const card = parent[host.index]
    const info = typeof card === 'string' ? { id: card } : { ...card }
    if (next.length) info.hosted = next
    else delete info.hosted
    parent[host.index] = info
    return replaceZone(p, host.zone, parent)
  }
  const side = owner(z)
  if (isId(z)) return { ...p, [side]: { ...p[side], identity: next[0] } }
  if (z === 'rig') return { ...p, rig: next }
  const [kind, id] = z.split('.')
  if (id) {
    const servers = p.servers ?? []
    const before = servers.find(s => s.id === id)
    const after = { ...before, id, [kind]: next }
    if (!after.root?.length && !after.ice?.length) return { ...p, servers: servers.filter(s => s !== before) }
    return { ...p, servers: before ? servers.map(s => (s === before ? after : s)) : [...servers, after] }
  }
  const field = fields[z]
  const pile = field === 'other' ? next.map(slot => removedCopy(idOf(slot)))
    : field === 'scored' || z === 'archives' ? next : next.map(idOf)
  return { ...p, [side]: { ...p[side], [field]: pile } }
}

// Two slots may contain the same ID. Track their original positions explicitly,
// carrying the whole path below a host when it moves.
function remapActions(p: Puzzle, next: Puzzle, z: string, destination: (i: number) => string | undefined) {
  if (!p.abilitiesUsed?.length) return next
  const copies = slots(p, z).map((_, i) => setupCopy(z, i))
  const uses = p.abilitiesUsed.flatMap(use => {
    const index = copies.findIndex(copy => use.copy === copy || use.copy.startsWith(copy + '.hosted.'))
    if (index < 0) return [use]
    const copy = destination(index)
    return copy ? [{ ...use, copy: copy + use.copy.slice(copies[index].length) }] : []
  })
  const updated = { ...next, abilitiesUsed: uses.length ? uses : undefined }
  return uses.length === p.abilitiesUsed.length ? updated : withGroupedFlags(updated, groupedFlags(p))
}

// Numbers retain an existing copy. Strings introduce a fresh card.
export function arrangeZone(p: Puzzle, z: string, order: (number | string)[]) {
  const pile = slots(p, z)
  const next = replaceZone(p, z, order.map(i => typeof i === 'number' ? pile[i] : i))
  return remapActions(p, next, z, i => {
    const index = order.indexOf(i)
    return index < 0 ? undefined : setupCopy(z, index)
  })
}
// A move consumes no extra card and can preserve the installed count.
export function hasRoom(p: Puzzle, z: string, from?: string) {
  if (isId(z)) return true
  const count = authorCardCounts(p)
  if (!from && count.total >= puzzleAuthorLimits.total) return false
  if (installedZone(p, z) && !(from && installedZone(p, from)) && count.installed >= puzzleAuthorLimits.installed) return false
  const host = hostOf(p, z)
  if (host) return hostHasRoom(host.slot)
  const site = z.split('.')[1]
  return (
    slots(p, z).length < (onTable(z) ? puzzleInstallLimit : puzzlePileLimit) &&
    (!site || (p.servers?.length ?? 0) < puzzleServerLimit || !!p.servers?.some(s => s.id === site))
  )
}
export function eligible(p: Puzzle, z: string, c: Card) {
  const host = hostOf(p, z)
  if (host) return accepts(host.slot, c)
  if (z.endsWith('Scored')) return c.type === 'agenda'
  if (c.side !== owner(z)) return false
  if (isId(z)) return c.type === 'identity'
  if (z === 'rig') return rigTypes.includes(c.type) && !isTrojan(c)
  if (z.startsWith('ice.')) return c.type === 'ice'
  if (z.startsWith('root.')) {
    return (
      rootTypes(z.slice(5)).includes(c.type) &&
      (c.type === 'upgrade' || slots(p, z).every(s => cards[idOf(s)].type === 'upgrade'))
    )
  }
  return c.type !== 'identity'
}

function depth(s: Slot): number {
  return Math.max(0, ...hostedCards(s).map(child => depth(child) + 1))
}

export function canMove(p: Puzzle, from: string, index: number, to: string) {
  const children = hostedZone(from, index)
  if (from === to || to === children || to.startsWith(children + '/')) return false
  const card = slots(p, from)[index]
  if (hostedCards(card).length && (!installedZone(p, to) || to.split('/').length - 1 + depth(card) > puzzleHostDepth))
    return false
  return eligible(p, to, cards[idOf(card)]) && hasRoom(p, to, from)
}

export function moveSlot(p: Puzzle, from: string, index: number, to: string) {
  const entries = slots(p, from).slice()
  const [card] = entries.splice(index, 1)
  const destHost = hostOf(p, to)
  const keepFace = destHost && hostRule(destHost.slot)?.face === 'either' && !installedZone(p, from) && fields[from] !== 'other'
  const slot = keepFace || (installedZone(p, from) && installedZone(p, to)) ? card : idOf(card)
  const remaining = replaceZone(p, from, entries)
  // Removing a sibling before the destination host shifts its address.
  if (to.startsWith(from + '/')) {
    const path = to.slice(from.length + 1).split('/')
    if (+path[0] > index + 1) path[0] = String(+path[0] - 1)
    to = from + '/' + path.join('/')
  }
  const dest = slots(remaining, to)
  const next = replaceZone(remaining, to, [...dest, slot])
  const puzzle = remapActions(p, next, from, i =>
    i === index ? setupCopy(to, dest.length) : setupCopy(from, i > index ? i - 1 : i))
  return { puzzle, zone: to, index: dest.length }
}
