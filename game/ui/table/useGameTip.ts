import { useEffect, useState } from 'react'
import { boardJumpMessage, gameTips, type GameTipId } from '../../gameTips.ts'
import type { TableControls, TableProps } from './useTableControls.ts'
import { keyLabel, type TableShortcuts } from './useTableShortcuts.ts'

// Only the install tip belongs inside a picker. Wait for an ordinary turn
// before suggesting shortcuts, so hints never interrupt a run or a decision.
export function useGameTip(match: TableProps, controls: TableControls, keyboard: TableShortcuts) {
  const { tips, board, picker } = controls
  const { decisionId, v } = board
  const { claimTip, seenTips } = match
  const turn = controls.onMove && v.phase === 'action' && !v.run && !v.prompt &&
    !board.chosen && !board.reading && !picker.picking && !board.discard
  const offers: Record<GameTipId, boolean> = {
    'program-install': tips.program,
    'board-jumps': turn && !!tips.jumps,
    'run-drag': turn && tips.run,
    'card-menu': turn && tips.menu && board.menu.plays.size > 0,
    'keyboard-hints': turn && !!keyboard.hintKey,
  }
  const eligible = (id: GameTipId) => tips.ready && offers[id] && !tips.used.includes(id)

  // A claim can finish after the player advances. Reserve it for the next
  // eligible decision in this match, even if the updated profile arrives first.
  const [claimed, setClaimed] = useState<GameTipId>()
  const [decision, setDecision] = useState<string>()
  const [declined, setDeclined] = useState<GameTipId[]>([])
  const [pending, setPending] = useState(false)
  const next = !pending && !claimed && (Object.keys(offers) as GameTipId[])
    .find(id => eligible(id) && !seenTips?.includes(id) && !declined.includes(id))
  useEffect(() => {
    if (!next || !claimTip) return
    const offer = () => {
      if (document.hidden) return
      document.removeEventListener('visibilitychange', offer)
      setPending(true)
      void claimTip(next).then(first => {
        if (first) setClaimed(next)
        else setDeclined(ids => [...ids, next])
      }, () => setDeclined(ids => [...ids, next])).finally(() => setPending(false))
    }
    document.addEventListener('visibilitychange', offer)
    offer()
    return () => document.removeEventListener('visibilitychange', offer)
  }, [next, claimTip])

  if (!claimed || !eligible(claimed) || !claimTip) return
  if (decision === undefined) setDecision(decisionId)
  else if (decision !== decisionId) return
  const tip = gameTips[claimed]
  return {
    id: claimed, title: tip.title, instruction: tip.instruction,
    message: claimed === 'board-jumps' ? boardJumpMessage(tips.jumps!) : tip.message,
    key: claimed === 'keyboard-hints' ? keyLabel(keyboard.hintKey!) : undefined,
    dismiss: () => setDecision(''),
  }
}
