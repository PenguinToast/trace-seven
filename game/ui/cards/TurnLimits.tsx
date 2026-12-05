import { useLayoutEffect, useRef } from 'react'
import type { Face } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { Glyph } from '../icons.tsx'
import './turnLimits.css'

// Only the limit is spent. The rest of the card can still be used, and
// an unused limit doesn't guarantee the ability can be used right now.
export function turnLimitNote(face: Face) {
  return face.turnLimits?.map(({ label, used }) =>
    label + (used ? ' · Spent this turn' : ' · Unused this turn')).join('\n')
}

export function TurnLimitDetails({ face }: { face: Face }) {
  const note = turnLimitNote(face)
  return note ? <span className="turn-limit-detail">{note}</span> : null
}

export function TurnNotch({ face }: { face: Face }) {
  const limits = face.turnLimits
  const state = !limits?.length ? undefined : limits.every(l => l.used) ? 'used' : limits.some(l => l.used) ? 'partial' : 'ready'
  const tab = useRef<HTMLSpanElement>(null)
  const rail = useRef<HTMLSpanElement>(null)
  const previous = useRef(state)
  useLayoutEffect(() => {
    const changed = previous.current && previous.current !== state
    previous.current = state
    const el = tab.current
    // Stamp only a change on an existing card. No measurements, playback
    // delay, or simulated use when mounting a board or seeking a replay.
    if (!changed || !el || el.closest('.still, [data-seek]')) return
    const stamp = el.animate([
      { transform: 'translateX(6px) scaleX(.35)' },
      { transform: 'translateX(-2px) scale(1.1,1.04)', offset: .55 },
      { transform: 'none' },
    ], { duration: duration(265), easing: 'ease-out', id: 'boardFeedback' })
    const edge = rail.current?.animate([
      { transform: 'scaleY(.1)', opacity: 0 }, { opacity: 1, offset: .28 },
      { transform: 'scaleY(1)', opacity: 0 },
    ], { duration: duration(320), id: 'boardFeedback' })
    return () => {
      stamp.cancel()
      edge?.cancel()
    }
  }, [state])
  if (!state) return null
  return (
    <span className="turn-notch" data-state={state} aria-hidden="true">
      <span className="turn-notch-tab" ref={tab}>
        <Glyph name="replay" />
        <Glyph name="check" />
      </span>
      <span className="turn-notch-edge" ref={rail} />
    </span>
  )
}
