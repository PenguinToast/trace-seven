import { useRef, type MouseEvent, type PointerEvent } from 'react'
import type { BoardControls } from './useTableControls.ts'
import { canBuffer, retargeted, spillsIntoAction, type PressTarget, type Tap } from './repeatAction.ts'

function stop(e: MouseEvent) {
  e.preventDefault()
  e.stopPropagation()
}

function target(element: EventTarget, board: BoardControls) {
  const button = (element as Element).closest<HTMLElement>('button, .subRow')
  if (!button) return
  const { action: key, sub, effect, shortcutCommand } = button.dataset
  const batch = button.matches('[data-effect], [data-collect], .triggerOrder > button')
  const third = button.matches('.basicCell:is([data-kind=purge], [data-kind=remove-tag])')
  const active = button.matches('button:not(:disabled):not([aria-disabled=true])')
  const action = active && key ? board.v.actions.find(a => a.key === key) : undefined
  const ability = action?.kind === 'ability' ||
    button.matches('.abilityUse, .windowPlay, .windowTools button, .hostFan .face, .hostFan .hostAction, .cardQuickMenu .quickMove')
  const executes = active && !!(key || sub !== undefined || batch || shortcutCommand)
  const press: PressTarget = {
    decision: board.decisionId,
    key: !executes ? undefined : key ?? sub ?? effect ?? shortcutCommand ?? 'batch',
    sub, action,
  }
  if (button.dataset.progress === 'ordinary' && action?.kind === 'continue' && !shortcutCommand) {
    // The timeline includes the table, branch and seat. Crossing into
    // a new turn, leaving the run or changing servers needs a fresh tap.
    press.progress = {
      scope: JSON.stringify([board.timeline, board.v.turn, board.v.active, board.v.run?.server]),
      decision: press.decision,
    }
  } else if (button.dataset.progress || action?.kind === 'continue' || action?.kind === 'jack-out' ||
      shortcutCommand || button.matches('.progressDock .unavailableAction')) {
    // A tap to read why Continue is disabled cannot authorize the next
    // pass if priority comes back before a second tap.
    press.progress = 'explicit'
  }
  return { button, batch, third, ability, executes, press }
}

export function useTapGuard(board: BoardControls, drawOnly: boolean) {
  const last = useRef<Tap & { drawOnly?: boolean }>(undefined)
  const down = useRef<{ touch?: Tap; press?: PressTarget; blocked?: boolean }>(undefined)

  function pointer(e: PointerEvent) {
    // WebKit sometimes moves a synthesized click toward the new button's
    // center despite consecutive touches at the same screen position.
    const tap = { x: e.clientX, y: e.clientY, at: e.timeStamp }
    const touch = e.pointerType === 'touch' ? tap : undefined
    const previous = last.current
    // Puzzle recording and planning have custom follow-ups, but whenever
    // the shared progress button appears it needs the same protection.
    const t = !drawOnly || (e.target as Element).closest('.progressDock')
      ? target(e.target, board) : undefined
    // The next screen may be a card, drag handle or modal with no
    // command key. Intercept the down event before it starts a gesture.
    if (previous?.progress && spillsIntoAction(previous, { ...tap, progress: t?.press.progress })) {
      down.current = { blocked: true }
      last.current = { ...previous, ...tap }
      return stop(e)
    }
    // Chromium can adjust even the initial touch target to a neighbor
    // in a tilted fan. Check the exposed card before lift or drag starts.
    const handCard = touch && (e.target as Element).closest('.hand .cardWrap')
    if (handCard) {
      const hit = document.elementFromPoint(e.clientX, e.clientY)?.closest('.hand .cardWrap')
      if (hit && hit !== handCard) {
        down.current = { blocked: true }
        return stop(e)
      }
    }
    // A root card, like a hosted one, can change from Advance to Score
    // while the pointer is still down, even beyond the double-tap interval.
    const watch = t && (t.press.progress || t.ability || t.batch || t.press.sub !== undefined ||
      t.button.matches('.panelCommand, .basicCell, .serverrow .face, .rig .face'))
    down.current = { touch, press: watch ? t.press : undefined }
  }

  function click(e: MouseEvent) {
    const previous = last.current, start = down.current
    last.current = down.current = undefined
    if (!e.detail) return
    if (start?.blocked) {
      last.current = previous
      return stop(e)
    }
    const t = target(e.target, board)
    const progress = !drawOnly || t?.button.closest('.progressDock') ? t?.press.progress : undefined
    if (!progress && !previous?.progress && !start?.press?.progress && (e.shiftKey || e.ctrlKey)) return
    const tap = start?.touch && e.timeStamp - start.touch.at < 500
      ? { ...start.touch, at: e.timeStamp } : { x: e.clientX, y: e.clientY, at: e.timeStamp }
    const action = t?.press.action
    const sub = t?.executes && t.press.sub !== undefined && !action ? t.press.decision + ':' + t.press.sub : undefined
    const repeat = action === board.repeatOffer ? action : undefined
    // Guided play and drafts have their own follow-ups. Even there,
    // collapsing the tag/virus column mustn't put Draw under a burst.
    const check = previous?.progress || (drawOnly || previous?.drawOnly ? t?.button.matches('.basicCell[data-kind=draw]') : t?.executes)
    const held = start?.press
    if (held && (held.progress || t?.executes) && (!t || retargeted(held, t.press, repeat)) ||
        check && spillsIntoAction(previous, { ...tap, repeat, sub, progress })) {
      last.current = { ...previous, ...tap, progress: previous?.progress ?? held?.progress }
      return stop(e)
    }
    // Help, artwork inspection and keyboard presses stay available. A
    // disabled or review row might become executable after the receipt.
    const buffer = !drawOnly && action && canBuffer(board.v, action)
    if (progress || t?.third || !drawOnly && (buffer || t?.press.sub !== undefined || t?.batch || t?.ability || action?.paidSub || action?.splitMask))
      last.current = { ...tap, sub, progress, drawOnly, repeat: buffer ? action : undefined }
  }

  return { pointer, click, cancel: () => { down.current = undefined } }
}
