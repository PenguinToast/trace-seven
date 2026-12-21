import { useRef, type MouseEvent, type PointerEvent } from 'react'
import type { BoardControls } from './useTableControls.ts'
import { canBuffer, retargeted, spillsIntoAction, type PressTarget, type Tap } from './repeatAction.ts'

function target(element: EventTarget, board: BoardControls) {
  const button = (element as Element).closest<HTMLElement>('button, .subRow')
  if (!button) return
  const { action: key, sub, effect, shortcutCommand } = button.dataset
  const batch = button.matches('[data-effect], [data-collect], .triggerOrder > button')
  const third = button.matches('.basicCell:is([data-kind=purge], [data-kind=remove-tag])')
  const active = button.matches('button:not(:disabled):not([aria-disabled=true])')
  const action = active && key ? board.v.actions.find(a => a.key === key) : undefined
  const ability = button.matches('.abilityUse, .windowPlay, .windowTools button, .hostFan .face, .hostFan .hostAction')
  const executes = active && !!(key || sub !== undefined || batch || shortcutCommand)
  const press = {
    decision: board.decisionId,
    key: !executes ? undefined : key ?? sub ?? effect ?? shortcutCommand ?? 'batch',
    sub, action,
  }
  return { button, batch, third, ability, executes, press }
}

export function useTapGuard(board: BoardControls, drawOnly: boolean) {
  const last = useRef<Tap & { drawOnly?: boolean }>(undefined)
  const down = useRef<{ touch?: Tap; press?: PressTarget; wrongCard?: boolean }>(undefined)

  function pointer(e: PointerEvent) {
    // WebKit sometimes moves a synthesized click toward the new button's
    // center despite consecutive touches at the same screen position.
    const touch = e.pointerType === 'touch' ? { x: e.clientX, y: e.clientY, at: e.timeStamp } : undefined
    // Chromium can adjust even the initial touch target to a neighbor
    // in a tilted fan. Check the exposed card before lift or drag starts.
    const handCard = touch && (e.target as Element).closest('.hand .cardWrap')
    if (handCard) {
      const hit = document.elementFromPoint(e.clientX, e.clientY)?.closest('.hand .cardWrap')
      if (hit && hit !== handCard) {
        down.current = { wrongCard: true }
        e.preventDefault()
        e.stopPropagation()
        return
      }
    }
    const t = !drawOnly && target(e.target, board)
    // A root card, like a hosted one, can change from Advance to Score
    // while the pointer is still down, even beyond the double-tap interval.
    const watch = t && (t.ability || t.batch || t.press.sub !== undefined ||
      t.button.matches('.panelCommand, .basicCell, .serverrow .face'))
    down.current = { touch, press: watch ? t.press : undefined }
  }

  function click(e: MouseEvent) {
    const previous = last.current, start = down.current
    last.current = down.current = undefined
    if (e.detail && start?.wrongCard) {
      e.preventDefault()
      e.stopPropagation()
      return
    }
    if (!e.detail || e.shiftKey || e.ctrlKey) return
    const t = target(e.target, board)
    if (!t) return
    const { press, executes, batch, third, ability, button } = t
    const { action } = press
    const tap = start?.touch && e.timeStamp - start.touch.at < 500
      ? start.touch : { x: e.clientX, y: e.clientY, at: e.timeStamp }
    const sub = executes && press.sub !== undefined && !action ? press.decision + ':' + press.sub : undefined
    const repeat = action === board.repeatOffer ? action : undefined
    // Guided play and drafts have their own follow-ups. Even there,
    // collapsing the tag/virus column mustn't put Draw under a burst.
    const check = drawOnly || previous?.drawOnly ? button.matches('.basicCell[data-kind=draw]') : executes
    if (executes && start?.press && retargeted(start.press, press, repeat) ||
        check && spillsIntoAction(previous, { ...tap, repeat, sub })) {
      last.current = { ...previous, ...tap }
      e.preventDefault()
      e.stopPropagation()
      return
    }
    // Help, artwork inspection and keyboard presses stay available. A
    // disabled or review row might become executable after the receipt.
    const buffer = !drawOnly && action && canBuffer(board.v, action)
    if (third || !drawOnly && (buffer || press.sub !== undefined || batch || ability || action?.paidSub || action?.splitMask))
      last.current = { ...tap, sub, drawOnly, repeat: buffer ? action : undefined }
  }

  return { pointer, click, cancel: () => { down.current = undefined } }
}
