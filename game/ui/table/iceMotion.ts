import { useCardArt } from '../cards/artwork.ts'
import { useLayoutEffect, useRef } from 'react'
import type { View } from '../../types.ts'
import { runIce } from '../../decisionLabels.ts'
import { boardEvents, eventRewind } from '../../engine/eventWindow.ts'
import { playBreakSound } from '../audio.ts'
import { groupBreaks } from './breakFeedback.ts'
import { animateIceFaces } from './iceRez.ts'
import { animateBreak, lightSubs } from './iceSignal.ts'
import { animateBoost } from './strengthSync.ts'
import { afterBoardScroll, clearOnInteraction } from './motionLifecycle.ts'

const rezzed = (v: View) => new Set(v.servers.flatMap(s => s.ice.filter(f => f.rezzed).map(f => f.uid)))

function cancel(moves: Animation[]) {
  for (const move of moves) move.cancel()
  moves.length = 0
}

// Automatic priority passes can arrive during a rez. Keep the effect
// until another play supersedes it, independently of the decision clock.
export function useIceMotion(view: View, timeline: string) {
  const cardArt = useCardArt()
  const previous = useRef(view)
  const stopSignal = useRef<(() => void) | undefined>(undefined)
  const effects = useRef({ rez: [] as Animation[], signal: [] as Animation[] })
  useLayoutEffect(() => {
    previous.current = view
    const { rez, signal } = effects.current
    return () => {
      cancel(rez)
      cancel(signal)
      stopSignal.current?.()
    }
  }, [timeline])
  useLayoutEffect(() => {
    const p = previous.current
    previous.current = view
    if (view === p) return
    const { rez, signal } = effects.current
    if (view.winner || document.documentElement.classList.contains('still') || eventRewind(p, view)) {
      cancel(rez)
      cancel(signal)
      stopSignal.current?.()
      return
    }
    const ice = view.run?.ice
    const before = rezzed(p), after = rezzed(view)
    const changed = before.size !== after.size || [...after].some(uid => !before.has(uid))
    const events = groupBreaks(boardEvents(p, view))
    const hits = events.flatMap(e => e.kind === 'run' && e.break?.indices.length ? [{ hit: e.break, boosts: e.boosts }] : [])
    const boosts = events.findLast(e => e.boosts)?.boosts
    // Let a newly rezzed piece of ice finish turning or unlocking
    // underneath the signal for an immediate subroutine break.
    if (changed || p.turn !== view.turn) cancel(rez)
    if (events.length || ice !== p.run?.ice || changed) {
      cancel(signal)
      stopSignal.current?.()
    }
    if (changed) animateIceFaces(p, view, rez, cardArt)
    if (ice && !hits.length) {
      if (after.has(ice) && !before.has(ice)) lightSubs(ice, 128, rez)
      else if (view.run?.phase === 'encounter-ice' &&
          (ice !== p.run?.ice || p.run?.phase !== 'encounter-ice') &&
          (after.has(ice) || runIce(view)?.rezzed)) lightSubs(ice, 0, signal)
    }
    // The decision panel can resize and scroll the mat when a selection
    // clears. Measure the endpoints after those layout effects run.
    if (hits.length || boosts) stopSignal.current = afterBoardScroll([], () => {
      const delay = boosts ? animateBoost(boosts, view, signal) : 0
      // One sound covers the batch. Follow the final break, just as
      // the strength roll follows the last boost. Offscreen hits are dry.
      let impactMs = 0
      for (const { hit, boosts: own } of hits) impactMs = animateBreak(hit, runIce(view), signal, own === boosts ? delay : 0)
      for (const move of signal) move.id = 'boardMotion'
      if (!hits.length) return
      const stop = playBreakSound(view, { impactMs, boosted: delay > 0 && hits.at(-1)?.boosts === boosts })
      const last = signal.at(-1)
      if (!stop || !last) return stop
      return clearOnInteraction(last, () => {
        // Let the last crack finish when the animation ends, even in fast replay.
        if (last.playState !== 'finished') stop()
      })
    })
    for (const move of [...rez, ...signal]) move.id = 'boardMotion'
  }, [timeline, view])
}
