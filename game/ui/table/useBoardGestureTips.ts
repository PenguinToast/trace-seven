import { useLayoutEffect, useRef, useState, type RefObject } from 'react'
import type { GameTipId } from '../../gameTips.ts'
import type { Action, View } from '../../types.ts'

type Area = 'hand' | 'servers'

// TurnJump observes which end of the mat is readable. Count a crossing
// only when the player panned vertically. Focus, game animation and
// rotating the device also scroll the mat without a user gesture.
export function trackCrossings(arena: HTMLElement, report: (jump?: Area) => void) {
  const events = new AbortController()
  const options = { signal: events.signal, passive: true }
  let from: Area | undefined, top = arena.scrollTop, crossings = 0
  let direction = 0, expires = 0, touchY = 0
  const reset = () => { direction = 0 }
  const pan = (dy: number) => {
    direction = Math.sign(dy)
    expires = performance.now() + 800 // include inertial scrolling
  }
  arena.addEventListener('wheel', e => { if (e.deltaY && !e.ctrlKey && !e.shiftKey) pan(e.deltaY) }, options)
  arena.addEventListener('touchstart', e => { touchY = e.touches[0].clientY }, options)
  arena.addEventListener('touchmove', e => {
    const y = e.touches[0].clientY
    if (e.touches.length === 1 && touchY !== y && !arena.querySelector('[data-dragging]')) pan(touchY - y)
    touchY = y
  }, options)
  window.addEventListener('pointerdown', reset, options)
  window.addEventListener('keydown', reset, options)
  window.addEventListener('resize', reset, options)
  return {
    observe(area: Area | undefined, jump: Area | undefined) {
      if (area) {
        if (from && from !== area && crossings < 2) {
          const manual = expires > performance.now() && direction * (arena.scrollTop - top) > 16
          crossings = manual ? crossings + 1 : 0
          reset()
        }
        from = area
        top = arena.scrollTop
      }
      report(crossings >= 2 ? jump : undefined)
    },
    close() { events.abort(); report(undefined) },
  }
}

export function useBoardGestureTips(v: View, decisionId: string, row: RefObject<HTMLDivElement | null>,
  learnTip?: (id: GameTipId) => void, seenTips?: readonly GameTipId[]) {
  const [jumps, onJumpTip] = useState<Area>()
  const trackJumps = !!learnTip && (!!jumps || !seenTips?.includes('board-jumps'))
  useLayoutEffect(() => {
    if (!trackJumps) return
    // The navigation bar and game menu also jump, outside the mat.
    const table = row.current?.closest('.tablePage')
    function learn(e: Event) {
      if (e.target instanceof Element && e.target.closest('.runnerJump, .boardJumps button'))
        learnTip?.('board-jumps')
    }
    table?.addEventListener('click', learn, true)
    return () => table?.removeEventListener('click', learn, true)
  }, [trackJumps, row, learnTip])

  const source = useRef<Action>(undefined)
  const [staged, setStaged] = useState<string>()
  const draggable = (a: Action) => !!a.runTargets?.length && !a.secondary &&
    (v.runner.hand.some(f => f.uid === a.card) || v.rig.some(f => f.uid === a.card))
  function moved(a: Action, server?: string, dragged?: boolean) {
    if (!learnTip || v.side !== 'runner') return
    if (draggable(a)) {
      source.current = server ? undefined : a
      if (server && dragged) {
        setStaged(undefined)
        learnTip('run-drag')
      } else if (server) setStaged(decisionId)
    } else if (source.current) {
      // Payment may intervene. Match the precise copy and a destination
      // it actually offered before counting a separate server choice.
      if (a.pickPurpose === 'run' && source.current.card === v.runSource?.uid &&
          source.current.runTargets?.includes(String(a.mode))) {
        source.current = undefined
        setStaged(decisionId)
      } else if (v.run || v.phase === 'action') source.current = undefined
    }
  }
  const runDrag = !!learnTip && !!staged && decisionId !== staged && !v.run && v.actions.some(draggable)
  return { jumps, onJumpTip: trackJumps ? onJumpTip : undefined, runDrag, moved }
}
