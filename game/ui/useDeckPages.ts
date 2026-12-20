import { useLayoutEffect, useRef, useState } from 'react'
import { clampPage } from './Pagination.tsx'

const size = 20

export function useDeckPages<T extends { id: string }>(hits: T[], selected: string | undefined, query: string, filter: string) {
  const results = useRef<HTMLDivElement>(null)
  const [view, setView] = useState(() => ({
    query, filter, page: selected ? Math.max(0, Math.floor(hits.findIndex(d => d.id === selected) / size)) : 0,
  }))
  const reset = query !== view.query || filter !== view.filter
  const page = clampPage(reset ? 0 : view.page, hits.length, size)
  if (page !== view.page) setView({ query, filter, page })

  const focusFirst = useRef(false)
  function select(page: number) {
    focusFirst.current = true
    setView({ query, filter, page })
  }
  useLayoutEffect(() => {
    const list = results.current!
    list.scrollTop = 0
    if (focusFirst.current) {
      // An ineligible page shares the chooser's scroll container. Focus
      // its first expandable row without opening a reason popover.
      const first = list.querySelector<HTMLButtonElement>('.ws-load, .useDeck')
      if (first?.ariaDisabled === 'true') {
        first.closest('article')?.scrollIntoView({ block: 'start' })
        first.closest('article')?.querySelector<HTMLButtonElement>('.deckChoice')?.focus({ preventScroll: true })
      } else first?.focus({ preventScroll: true })
    }
    focusFirst.current = false
  }, [page, query, filter])
  useLayoutEffect(() => {
    results.current?.querySelector('[aria-current], article[data-current]')?.scrollIntoView({ block: 'nearest' })
  }, [])
  return {
    results,
    visible: hits.slice(page * size, (page + 1) * size),
    pagination: { page, size, total: hits.length, select },
  }
}
