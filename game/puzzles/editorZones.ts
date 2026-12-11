import { cards, type Card } from '../catalog.ts'
import type { Translate } from '../engine/messageFormat.ts'
import { centralIds } from '../engine/state.ts'
import {
  puzzleInstallLimit,
  puzzlePileLimit,
  puzzleServerLimit,
  rigTypes,
  rootTypes,
  type Puzzle,
  type PuzzleZone,
  type Slot,
} from './types.ts'
import { authorCardCounts, puzzleAuthorLimits } from './author.ts'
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
const fields: Record<string, 'hand' | 'deck' | 'discard' | 'scored'> = {
  hq: 'hand',
  grip: 'hand',
  rd: 'deck',
  stack: 'deck',
  heap: 'discard',
  archives: 'discard',
  corpScored: 'scored',
  runnerScored: 'scored',
}
export const idOf = (s: Slot) => (typeof s === 'string' ? s : s.id)
export const isId = (z: string) => z.endsWith('Id')
export const onTable = (z: string) => z === 'rig' || z.includes('.')
export const owner = (z: string) => (/^(runner|grip|heap|stack|rig)/.test(z) ? 'runner' : 'corp')
export const isDeck = (z: string) => z === 'rd' || z === 'stack'

export function siteTitle(site: string, t: Translate) {
  return site.startsWith('remote') ? t('Server {n}', { n: site.slice(6) }) : t(piles[site])
}
export function zoneTitle(z: string, t: Translate) {
  const [kind, site] = z.split('.')
  if (site) return siteTitle(site, t) + ' · ' + t(kind === 'ice' ? 'Ice' : 'Root')
  const side = t(owner(z) === 'runner' ? 'Runner' : 'Corp')
  if (isId(z)) return side + ' · ' + t('Identity')
  if (z.endsWith('Scored')) return t('{0} score area', { 0: side })
  return t(piles[z])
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
    ...siteNames(p).flatMap(id => ['root.' + id, 'ice.' + id]),
  ]
}
export function slots(p: Puzzle, z: string): Slot[] {
  const [name, site] = z.split('.')
  return isId(z) ? [p[owner(z)].identity] : puzzleZone(p, name as PuzzleZone, site)
}
export function nextRemote(p: Puzzle) {
  let n = 1
  while (p.servers?.some(s => s.id === 'remote' + n)) n++
  return 'remote' + n
}

// Keep instance state when moving between installed zones. Piles store only IDs.
export function replaceZone(p: Puzzle, z: string, next: Slot[]): Puzzle {
  const side = owner(z)
  if (isId(z)) return { ...p, [side]: { ...p[side], identity: idOf(next[0]) } }
  if (z === 'rig') return { ...p, rig: next }
  const [kind, id] = z.split('.')
  if (id) {
    const servers = p.servers ?? []
    const before = servers.find(s => s.id === id)
    const after = { ...before, id, [kind]: next }
    if (!after.root?.length && !after.ice?.length) return { ...p, servers: servers.filter(s => s !== before) }
    return { ...p, servers: before ? servers.map(s => (s === before ? after : s)) : [...servers, after] }
  }
  return { ...p, [side]: { ...p[side], [fields[z]]: next.map(idOf) } }
}
// A move consumes no extra card and can preserve the installed count.
export function hasRoom(p: Puzzle, z: string, from?: string) {
  if (isId(z)) return true
  const count = authorCardCounts(p)
  if (!from && count.total >= puzzleAuthorLimits.total) return false
  if (onTable(z) && !(from && onTable(from)) && count.installed >= puzzleAuthorLimits.installed) return false
  const site = z.split('.')[1]
  return (
    slots(p, z).length < (onTable(z) ? puzzleInstallLimit : puzzlePileLimit) &&
    (!site || (p.servers?.length ?? 0) < puzzleServerLimit || !!p.servers?.some(s => s.id === site))
  )
}
export function eligible(p: Puzzle, z: string, c: Card) {
  if (z.endsWith('Scored')) return c.type === 'agenda'
  if (c.side !== owner(z)) return false
  if (isId(z)) return c.type === 'identity'
  if (z === 'rig') return rigTypes.includes(c.type)
  if (z.startsWith('ice.')) return c.type === 'ice'
  if (z.startsWith('root.')) {
    return (
      rootTypes(z.slice(5)).includes(c.type) &&
      (c.type === 'upgrade' || slots(p, z).every(s => cards[idOf(s)].type === 'upgrade'))
    )
  }
  return c.type !== 'identity'
}
