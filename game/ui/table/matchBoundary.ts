import { useCallback, useLayoutEffect, useState } from 'react'
import type { View } from '../../types.ts'
import type { Brief, TableAnimations } from '../../protocol.ts'
import { duration } from '../animationSpeed.ts'
import { playMatchSound } from '../audio.ts'
import { finaleFor, finaleMs, type Finale, boundaryStyle, type BoundaryStyle, type Moment } from './boundaryPolicy.ts'

export type Boundary = {
  style: BoundaryStyle
  live: boolean
  animate: boolean
  ms: number
  finale?: Finale
  skip: () => void
}

const lengths = {
  opening: { handshake: 790, crosscut: 1140 },
  result: { handshake: 780, crosscut: 1030 },
}

type Transition = { branch: number; finished: boolean; live?: Moment }

// Mounting an existing match is silent, even on the mulligan or result screen.
// A rewind can lead to a second genuine finish on a new branch. Neither a
// notification about the same result nor leaving Final board is a new finish.
export function useMatchBoundary(b: Brief, fresh: boolean, reviewing: boolean, view: View, choices?: TableAnimations): Boundary | undefined {
  const finished = !!b.winner
  const moment = finished ? 'result' : 'opening'
  const style = boundaryStyle(b, moment)
  const [edge, update] = useState<Transition>(() => ({
    branch: b.branch, finished, live: fresh && !finished && style ? 'opening' : undefined,
  }))
  if (b.branch !== edge.branch || finished !== edge.finished) {
    update({ branch: b.branch, finished,
      live: style && finished && !edge.finished && b.branch === edge.branch && !reviewing ? 'result' : undefined,
    })
  } else if (reviewing && edge.live) update({ branch: b.branch, finished })

  const skip = useCallback(() => update(old => old.live ? { ...old, live: undefined } : old), [])
  const live = !!style && !reviewing && edge.live === moment && edge.branch === b.branch
  const still = document.documentElement.classList.contains('still')
  const finale = live ? finaleFor(view, choices) : undefined
  const ms = style && !still ? duration(finale ? finaleMs(finale) : lengths[moment][style]) : 0
  const sound = !finished ? 'opening' : b.winner === b.side ? 'win' : 'loss'

  useLayoutEffect(() => {
    if (!live || !style) return
    const stop = playMatchSound(style, sound, ms)
    // A short, stationary audio cue still plays at reduced motion.
    // Let the final chord decay past the reveal. An early skip still
    // fades it, and leaving the table stops all pending game effects.
    let completed = false
    const timer = window.setTimeout(() => { completed = true; skip() }, ms || 300)
    const leave = () => { if (document.hidden) skip() }
    document.addEventListener('visibilitychange', leave)
    return () => {
      window.clearTimeout(timer)
      document.removeEventListener('visibilitychange', leave)
      if (!completed) stop()
    }
  }, [live, style, sound, ms, skip])
  return style ? { style, live, animate: live && ms > 0, ms, skip, finale } : undefined
}
