import { useCardArt } from '../cards/artwork.ts'
import { useLayoutEffect, useRef } from 'react'
import type { View } from '../../types.ts'
import { boardEvents } from '../../logEvents.ts'
import { groupBreaks } from './breakFeedback.ts'
import { animateIceFaces } from './iceRez.ts'
import { animateBreak, lightSubs } from './iceSignal.ts'

const rezzed = (v: View) => new Set(v.servers.flatMap(s => s.ice.filter(f => f.rezzed).map(f => f.uid)))

function cancel(moves: Animation[]) {
  for (const move of moves) move.cancel()
  moves.length = 0
}

// Automatic priority passes can arrive during a flip. Keep the effect
// until another play supersedes it, independently of the decision clock.
export function useIceMotion(view: View, timeline: string) {
  const cardArt = useCardArt()
  const previous = useRef(view)
  const frame = useRef(0)
  const effects = useRef({ rez: [] as Animation[], signal: [] as Animation[] })
  useLayoutEffect(() => {
    previous.current = view
    const { rez, signal } = effects.current
    return () => {
      cancel(rez)
      cancel(signal)
      cancelAnimationFrame(frame.current)
    }
  }, [timeline])
  useLayoutEffect(() => {
    const p = previous.current
    previous.current = view
    if (view === p) return
    const { rez, signal } = effects.current
    if (view.winner || document.documentElement.classList.contains('still') ||
        (view.logCount ?? 0) < (p.logCount ?? 0)) {
      cancel(rez)
      cancel(signal)
      cancelAnimationFrame(frame.current)
      return
    }
    const ice = view.run?.ice
    const before = rezzed(p), after = rezzed(view)
    const changed = before.size !== after.size || [...after].some(uid => !before.has(uid))
    const events = groupBreaks(boardEvents(p, view))
    const hits = events.flatMap(e => e.kind === 'run' && e.break ? [e.break] : [])
    if (changed || hits.length || p.turn !== view.turn) cancel(rez)
    if (events.length || ice !== p.run?.ice || changed) {
      cancel(signal)
      cancelAnimationFrame(frame.current)
    }
    if (changed) animateIceFaces(p, view, rez, cardArt)
    if (ice && after.has(ice) && !hits.length) {
      if (!before.has(ice)) lightSubs(ice, 128, rez)
      else if (view.run?.phase === 'encounter-ice' &&
          (ice !== p.run?.ice || p.run?.phase !== 'encounter-ice')) lightSubs(ice, 0, signal)
    }
    // The decision panel can resize and scroll the mat when a selection
    // clears. Measure the endpoints after those layout effects run.
    if (hits.length) frame.current = requestAnimationFrame(() => {
      if (document.documentElement.classList.contains('still')) return
      for (const hit of hits) animateBreak(hit, signal)
      for (const move of signal) move.id = 'boardMotion'
    })
    for (const move of [...rez, ...signal]) move.id = 'boardMotion'
  }, [timeline, view])
}
