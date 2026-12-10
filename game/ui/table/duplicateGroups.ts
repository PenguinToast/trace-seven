import type { Action, Face, Server, Side, View } from '../../types.ts'
import { centrals, serverOrder } from './presentation.ts'

// Lay copies beside the first one, preserving arrival order inside
// each stack. Ungroupable items keep their own place in the row.
export function copyGroups<T>(items: readonly T[], key: (item: T) => string | undefined) {
  const groups: T[][] = []
  const known = new Map<string, T[]>()
  for (const item of items) {
    const id = key(item)
    const group = id === undefined ? undefined : known.get(id)
    if (group) group.push(item)
    else {
      const next = [item]
      groups.push(next)
      if (id !== undefined) known.set(id, next)
    }
  }
  return groups
}

export function groupByFirst<T>(items: readonly T[], key: (item: T) => string | undefined) {
  return copyGroups(items, key).flatMap(group => group.map((item, index) => ({ item, index, size: group.length })))
}

export const copyKey = (card: Face) => card.id && !card.facedown && !card.hosted?.length
  ? card.id + '/' + (card.face ?? 0) : undefined

// Compact the decision panel only. Board shortcuts and saved menus still
// address the original copies, including during inspection and replay.
export function sourceChoices(actions: Action[], interchangeable: View['interchangeable']) {
  if (!interchangeable?.length) return { shown: actions }
  const first = new Map(interchangeable.flatMap(group => group.map(uid => [uid, group[0]] as const)))
  const groups = copyGroups(actions, a => first.get((a.trigger ? a.card : a.accessUid) ?? ''))
  return {
    shown: groups.map(group => group[0]),
    counts: new Map(groups.filter(group => group.length > 1).map(group => [group[0], group.length])),
  }
}

export function remoteGroups(servers: Server[], side: Side, stack: boolean, objectives: readonly string[] = []) {
  // Always group from the Corp's seat. Mirroring afterwards keeps
  // the same neighbors on both boards, even with intervening remotes.
  const groups = groupByFirst(serverOrder(servers, 'corp'), s => {
    if (!stack || centrals[s.id] || s.ice.length || s.root.length !== 1 ||
        s.marked || objectives.includes(s.id)) return
    return copyKey(s.root[0])
  })
  return side === 'corp' ? groups : groups.reverse().map(g => ({ ...g, index: g.size - g.index - 1 }))
}
