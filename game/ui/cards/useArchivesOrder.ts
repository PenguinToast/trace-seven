import { useCallback, useLayoutEffect, useMemo, useReducer } from 'react'
import type { Action } from '../../types.ts'
import type { cardChoices } from '../table/board.ts'

type Items = NonNullable<ReturnType<typeof cardChoices>>['items']
type Row = { item: Items[number]; a: Action; copies: Action[]; open: boolean }
export type ArchivesOrder = { slots: string[]; expanded: Set<string> }

// Only public slots survive a decision. Each row and each selectable
// action comes from the new offer, even when a copy changes its tools.
const slot = (a: Action) => a.card ?? a.key
export function archivesRows(items: Items, order?: ArchivesOrder) {
  const pending = new Set(items.flatMap(g => g.copies.map(slot)))
  const kept = order?.slots.filter(id => pending.delete(id)) ?? []
  const rank = new Map([...kept, ...pending].map((id, i) => [id, i]))
  const position = (a: Action) => rank.get(slot(a))!
  const rows: Row[] = []
  for (const group of items) {
    const copies = group.copies.slice().sort((a, b) => position(a) - position(b))
    const first = copies[0]
    const item = first === group.a ? group : { ...group, a: first }
    // Newly eligible copies go last. If offers became interchangeable
    // while separated, keep them apart until the player regroups them.
    const split = position(copies.at(-1)!) - position(first) >= copies.length
    const open = copies.length > 1 && (split || copies.some(a => order?.expanded.has(slot(a))))
    if (open) for (const a of copies) rows.push({ item, open, a, copies: [a] })
    else rows.push({ item, open, a: first, copies })
  }
  return rows.sort((a, b) => position(a.a) - position(b.a))
}

function remember(rows: Row[]): ArchivesOrder {
  return {
    slots: rows.flatMap(r => r.copies.map(slot)),
    expanded: new Set(rows.filter(r => r.open).map(r => slot(r.a))),
  }
}

export function useArchivesOrder({ archivesOrder }: { archivesOrder: { current?: ArchivesOrder } }, items: Items) {
  const [revision, update] = useReducer(n => n + 1, 0)
  const rows = useMemo(() => archivesRows(items, archivesOrder.current), [items, archivesOrder, revision])
  useLayoutEffect(() => { archivesOrder.current = remember(rows) }, [archivesOrder, rows])
  const move = useCallback((from: number, to: number) => {
    if (from === to || !rows[from] || !rows[to]) return
    const next = rows.slice()
    next.splice(to, 0, ...next.splice(from, 1))
    archivesOrder.current = remember(next)
    update()
  }, [archivesOrder, rows])
  const expand = useCallback((key: string) => {
    const row = rows.find(r => r.item.a.key === key)
    if (!row) return
    const next = remember(rows)
    if (row.open) {
      const group = new Set(row.item.copies.map(slot))
      const same = next.slots.filter(id => group.has(id))
      const start = next.slots.indexOf(same[0])
      next.slots = next.slots.filter(id => !group.has(id))
      next.slots.splice(start, 0, ...same)
    }
    for (const a of row.item.copies) {
      if (row.open) next.expanded.delete(slot(a))
      else next.expanded.add(slot(a))
    }
    archivesOrder.current = next
    update()
  }, [archivesOrder, rows])
  return { rows, move, expand }
}
