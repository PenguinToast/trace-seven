import { decisionPrompt } from './prompts.ts'
import { useEffect, useReducer, useRef, useState } from 'react'
import { boardJumpMessage, gameTips, type TableTipId } from '../../gameTips.ts'
import type { TableControls, TableProps } from './useTableControls.ts'
import { tipTargets } from './tipTargets.ts'
import { keyLabel, type TableShortcuts } from './useTableShortcuts.ts'

// Only the install tip belongs inside a picker. Wait for an ordinary turn
// before suggesting shortcuts, so hints never interrupt a run or a decision.
export function useGameTip(match: TableProps, controls: TableControls, keyboard: TableShortcuts) {
  const { tips, board, picker } = controls
  const { decisionId, v } = board
  const { claimTip, seenTips } = match
  const clear = controls.onMove && !board.chosen && !board.reading && !picker.picking && !board.discard
  const turn = clear && v.phase === 'action' && !v.run && !decisionPrompt(v)
  const offers: Record<TableTipId, boolean> = {
    'opponent-moves': clear && !!match.snap.opponentPaceOpening && !!controls.opponentPace?.shouldOffer,
    'program-install': tips.program,
    'board-jumps': turn && !!tips.jumps,
    'run-drag': turn && tips.run,
    'card-menu': turn && tips.menu && board.menu.plays.size > 0,
    'keyboard-hints': turn && !!keyboard.hintKey,
  }
  const eligible = (id: TableTipId) => offers[id] && !tips.used.includes(id)

  const ids = Object.keys(offers) as TableTipId[]
  const claims = useRef(new Map<TableTipId, 'pending' | 'reserved' | 'done'>())
  const [active, show] = useState<{ id: TableTipId, decision: string }>()
  const [deferred, defer] = useState<{ ids: TableTipId[], decision: string }>()
  const [, wake] = useReducer(n => n + 1, 0)
  const pointer = useRef(false)
  const enabled = !!claimTip
  const ready = enabled && tips.ready
  const candidates = ids.filter(id => eligible(id) &&
    !(deferred?.decision === decisionId && deferred.ids.includes(id)) &&
    (claims.current.get(id) === 'reserved' || (!claims.current.has(id) && !seenTips?.includes(id))))
  const waiting = !active && ready && candidates.length > 0
  // Keep and Redraw must not race the profile claim. Release the hand
  // on a failed or slow connection even if the request never settles.
  const [released, releaseHand] = useState<string>()
  const pendingHand = !active && ready && released !== decisionId && v.phase === 'mulligan' &&
    eligible('opponent-moves') && (candidates.includes('opponent-moves') || claims.current.get('opponent-moves') === 'pending')
  useEffect(() => {
    if (!pendingHand) return
    const timer = setTimeout(() => releaseHand(decisionId), 1200)
    return () => clearTimeout(timer)
  }, [decisionId, pendingHand])

  // The profile reply can arrive in the middle of a gesture or while
  // another dialog owns focus. Recheck after the click and dialog close.
  useEffect(() => {
    if (!enabled) return
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    const release = () => { pointer.current = false }
    window.addEventListener('pointerdown', () => { pointer.current = true }, options)
    window.addEventListener('pointerup', release, options)
    window.addEventListener('pointercancel', release, options)
    window.addEventListener('blur', release, { signal: events.signal })
    return () => { events.abort(); release() }
  }, [enabled])
  useEffect(() => {
    if (!waiting) return
    const events = new AbortController()
    let frame = 0
    const retry = () => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(wake)
    }
    for (const event of ['pointerup', 'pointercancel', 'visibilitychange', 'close', 'resize'])
      window.addEventListener(event, retry, { capture: true, signal: events.signal })
    return () => { events.abort(); cancelAnimationFrame(frame) }
  }, [waiting])

  // Keep a successful claim if the board changed before the profile
  // replied. Other tips can still appear until this one fits again.
  useEffect(() => {
    if (!waiting || !claimTip || document.hidden || pointer.current) return
    const states = claims.current
    if ([...states.values()].includes('pending')) return
    if ([...document.querySelectorAll('dialog[open]')].some(dialog =>
      !picker.picking || !dialog.querySelector('.pickSheet'))) return
    const next = candidates.find(id => tipTargets(id, controls).length)
    if (!next) return
    if (states.get(next) === 'reserved') {
      states.set(next, 'done')
      show({ id: next, decision: decisionId })
      // Don't stack simultaneous offers. New gestures can still trigger
      // another tip without spending a click or waiting for a new match.
      defer({ decision: decisionId, ids: ids.filter(id => id !== next && eligible(id)) })
      return
    }
    states.set(next, 'pending')
    void claimTip(next).catch(() => false).then(first => {
      states.set(next, first ? 'reserved' : 'done')
      wake()
    })
  })

  if (!active) return { pendingHand }
  const { id } = active
  if (active.decision !== decisionId || !ready || !eligible(id)) {
    show(undefined)
    return { pendingHand }
  }
  const tip = gameTips[id]
  return { pendingHand, tip: {
    id, keys: keyboard.keys, title: tip.title, instruction: tip.instruction,
    message: id === 'board-jumps' ? boardJumpMessage(tips.jumps!) : tip.message,
    key: id === 'keyboard-hints' ? keyLabel(keyboard.hintKey!) : undefined,
    dismiss: () => show(undefined),
  } }
}
