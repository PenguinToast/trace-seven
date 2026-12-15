import { useEffect, useRef } from 'react'
import { routeUrl, type Route } from './routeUrl.ts'
import type { Playback } from './table/Review.tsx'

// A seek changes the current bookmark, never the browser's Back stack.
// Throttle drag and playback updates so bookmarks keep up even at 4×
// without flooding the browser's history API.
export function useReplayAddress(route: Route, playback?: Playback) {
  const nextWrite = useRef(0)
  const move = playback?.index
  const retry = playback?.retryView
  const perspective = retry ?? playback?.tape.perspective
  const legacy = !playback?.tape.moves
  useEffect(() => {
    if (move === undefined) return
    const path = route.page === 'shared' ? routeUrl({ ...route, move, legacy })
      : route.page === 'admin' && route.adminTable?.mode === 'replay'
        ? routeUrl({ ...route, adminTable: { ...route.adminTable, move, legacy } })
      : route.page === 'table' && route.replay ? routeUrl({ ...route, replay: { move, perspective, legacy } }) : undefined
    if (!path || path === location.pathname + location.search + location.hash) return
    if (retry) {
      history.replaceState(history.state, '', path)
      return
    }
    const original = location.href
    const timer = window.setTimeout(() => {
      if (location.href !== original) return
      history.replaceState(history.state, '', path)
      nextWrite.current = performance.now() + 400
    }, Math.max(0, nextWrite.current - performance.now()))
    return () => clearTimeout(timer)
  }, [route, move, perspective, legacy, retry])
}
