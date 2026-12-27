import { useCallback, useLayoutEffect, useContext, useState } from 'react'
import { TablePreferences } from './TablePreferences.tsx'
import { focusTarget } from './focus.ts'
import { serverShortcut, shortcutForKey, shortcutKey, slots, type Bindings, type Shortcut } from './shortcuts.ts'
import type { TableControls, TableProps } from './useTableControls.ts'
import { useShallowStable, useTableEvents } from './useTableEvents.ts'

type Group = 'servers' | 'actions' | 'board' | 'subs'
type Area = Group | 'prepare'
const groups: Group[] = ['subs', 'actions', 'servers', 'board']
const waitingKeys: Shortcut[] = ['hold', 'timing', 'prepare', 'cancelPrepare', 'log']
const locations = {
  prepare: '.prepareChoices button[data-prepare]',
  subs: '.breakPicker .subRow[aria-pressed], .firingPicker button.subRow',
  servers: '.serverrow .sitename[data-action], .serverrow .siteRun, .serverrow .addSite',
  board: ':is(.rig, .serverrow, .scoreTray) .face.available:not(.lit, [data-blocked])',
  actions: [
    '.commands [data-action]', '.commands > button', '.basicActions [data-action]', '.triggerPayouts > div:first-child button', '.triggerOrder > button',
    '.breakPicker button:not([popovertarget], .abilityInspect)', '.traceBid fieldset button:not(.traceStep button)', '.fundingPanel [data-action]',
    '.abilityUse', '.leaveDamage', '.windowPlay', '.windowTools button', '.commitDiscards', '.respondNow',
  ].join(', '),
}

function available(button: HTMLButtonElement) {
  return button.matches(':enabled:not([aria-disabled=true])') &&
    !button.closest('[inert], [hidden], dialog') && button.getClientRects().length > 0
}

// The panel can group, reorder and hide actions. Use the actual buttons in
// presentation order for both the labels and the second key of a sequence.
function targets(table: HTMLElement, group: Area) {
  return [...table.querySelectorAll<HTMLButtonElement>(locations[group])].filter(available)
}

function hand(table: HTMLElement) {
  // Keep locked discards in the count so the keys always track hand positions.
  return [...table.querySelectorAll<HTMLButtonElement>('.hand .face, .discardHand .markDiscard')]
}

function targetKey(button: HTMLButtonElement, group: Area, index: number) {
  // The printed number must not move when earlier rows become unavailable.
  if (group === 'subs') return slots[Number(button.dataset.sub)]
  return group === 'servers' ? serverShortcut(button.closest<HTMLElement>('[data-site]')!.dataset.site!) : slots[index]
}

export function keyLabel(key: string) {
  return key.replace('Shift+', '⇧')
}

export function showKeys(table: HTMLElement, keys: Bindings, group: Area | undefined, playing: boolean) {
  const marked = new Set<HTMLElement>()
  function clear() {
    for (const el of marked) delete el.dataset.keycap
    marked.clear()
  }
  function update() {
    // Read layout before writing any badges. A short key like C takes
    // precedence over the equivalent A + position in the full overlay.
    const labels = new Map<HTMLButtonElement, string>()
    if (!group || group === 'subs' || group === 'prepare') {
      for (const button of table.querySelectorAll<HTMLButtonElement>('button[data-shortcut], .logLink, .compactLog')) {
        const id = (button.dataset.shortcut ?? 'log') as Shortcut
        if (group === 'subs' && id !== 'break') continue
        if (group === 'prepare' && id !== 'prepare' && id !== 'cancelPrepare') continue
        if (keys[id] && available(button) && (playing || waitingKeys.includes(id)))
          labels.set(button, keyLabel(keys[id]))
      }
      if (playing && !group) hand(table).slice(0, slots.length).forEach((button, i) => {
        if (keys[slots[i]] && available(button)) labels.set(button, keyLabel(keys[slots[i]]))
      })
    }
    if (playing || group === 'prepare') for (const area of group ? [group] : groups) {
      if (!group && !keys[area]) continue
      targets(table, area).forEach((button, i) => {
        const id = targetKey(button, area, i)
        if (id && keys[id] && !labels.has(button))
          labels.set(button, (group ? '' : keyLabel(keys[area]) + ' ') + keyLabel(keys[id]))
      })
    }
    const removed = new Set(marked)
    for (const [button, label] of labels) {
      const anchor = button.closest<HTMLElement>('.cardWrap') ?? button
      if (anchor.dataset.keycap !== label) anchor.dataset.keycap = label
      marked.add(anchor)
      removed.delete(anchor)
    }
    for (const anchor of removed) {
      delete anchor.dataset.keycap
      marked.delete(anchor)
    }
  }
  update()
  // Trace amounts, grouped triggers, score trays and discard marks can
  // change locally without changing the table snapshot.
  const observer = new MutationObserver(update)
  for (const el of table.querySelectorAll('.task, .basicActions, .progressDock, .discardHand, .players'))
    observer.observe(el, { subtree: true, childList: true, attributeFilter: ['disabled', 'aria-disabled', 'open'] })
  window.addEventListener('resize', update)
  return () => {
    window.removeEventListener('resize', update)
    observer.disconnect()
    clear()
  }
}

export function useTableShortcuts(match: TableProps, controls: TableControls) {
  const { keyboardMove, motion, covered, onMove, options, board, back } = controls
  const { v, chosen, disabled, drag, breaks, open, select, decisionId } = board
  const { keys, bind, enabled, enable } = useContext(TablePreferences)!
  const [show, setShow] = useState(false)
  const [navigated, setNavigated] = useState(false)
  const [preparing, setPreparing] = useState(false)
  const [prefix, setPrefix] = useState<{ area: Group; empty: boolean }>()
  const live = !!match.command && !match.review && !match.snap.spectator && !v.winner && !covered
  const playing = live && (onMove || !!board.responses) && !disabled && !drag
  const group = enabled && playing ? prefix?.area : undefined
  const hints = live && enabled && show
  const cancel = useCallback(() => setPrefix(undefined), [])
  const toggle = () => {
    if (!show) board.learnTip?.('keyboard-hints')
    cancel()
    setShow(!show)
  }
  // Reset only on a change of context, and only if a sequence is active.
  // Even setting the same state here can schedule another table render.
  useLayoutEffect(() => {
    if (prefix) cancel()
  }, [decisionId, chosen, board.reading, playing, controls.popup, enabled, board.planning])
  useLayoutEffect(() => {
    if (preparing) setPreparing(false)
  }, [decisionId, v.prepared, chosen, board.reading, live])
  const area = preparing && enabled && (keyboardMove.current || hints) ? 'prepare' : group
  useLayoutEffect(() => {
    if (area || hints) return showKeys(motion.table.current!, keys, area, playing)
  }, [keys, area, hints, playing, board, options.more])
  const events = useTableEvents({
    toggle,
    keysDown(e: KeyboardEvent) {
      const table = motion.table.current!
      const target = e.target
      if (!(target instanceof HTMLElement) || e.defaultPrevented || e.isComposing || e.metaKey || e.ctrlKey ||
          e.altKey || target.isContentEditable || target.closest('input, textarea, select, [role=textbox], [role=combobox], [role=separator]') ||
          covered || drag) return
      // Holding Enter while a move opens a dialog must not activate its
      // newly focused button. Navigation arrows may repeat.
      if (e.repeat && !e.key.startsWith('Arrow')) {
        if (e.key === 'Enter' && (table.contains(target) || target.closest('.hostFan'))) e.preventDefault()
        return
      }
      if (document.querySelector('dialog[open]')) return
      keyboardMove.current = true
      if (e.key === 'Escape') {
        if (document.querySelector('.statTip:popover-open')) return
        const dismiss = table.querySelector<HTMLButtonElement>('.logDismiss')
        if (dismiss && target.closest('.logNotice, .turnUpdate')) dismiss.click()
        else if (preparing) {
          e.preventDefault()
          setPreparing(false)
          focusTarget(table.querySelector<HTMLElement>('.prepareToggle'))
        } else if (group) {
          if (group === 'subs') breaks.clear()
          cancel()
          table.querySelector<HTMLElement>('.task:not([hidden]), .discardHand')?.focus({ preventScroll: true })
        } else if (target.closest('.discardHand') && table.querySelector('.resetDiscards:enabled'))
          table.querySelector<HTMLButtonElement>('.resetDiscards')!.click()
        else if (breaks.picked.length) breaks.clear()
        else if (chosen || board.reading || options.more || options.advice) back()
        else if (board.planning) {
          e.preventDefault()
          board.togglePlan?.()
        } else if (hints) setShow(false)
        else if (dismiss && !document.querySelector('.chatPreview, .rewindNotice:popover-open')) dismiss.click()
        else if (target.closest('.serverrow')) table.querySelector<HTMLElement>('.task')?.focus()
        return
      }
      const noticeNavigation = () => {
        const el = document.activeElement
        if (el !== target && table.contains(el) && el?.closest('.task, .basicActions, .progressDock, .arena, .players')) setNavigated(true)
      }
      const track = !navigated && live && enabled && keys.hints && board.learnTip
      if (e.key === 'Tab') {
        if (track) requestAnimationFrame(noticeNavigation)
        return cancel()
      }
      if (live && !e.shiftKey && e.key.startsWith('Arrow')) {
        const horizontal = e.key === 'ArrowRight' || e.key === 'ArrowLeft'
        const row = target.closest<HTMLElement>('.basicActions')
        const area = preparing ? 'prepare' : group ?? (target.closest('.serverrow') ? 'servers' :
          row || (!horizontal && target.closest('.task, .progressDock')) ? 'actions' : undefined)
        if (!area) return
        // Left/right stay in the row. Up/down traverse the entire decision.
        const buttons = targets(horizontal && row && area === 'actions' ? row : table, area)
        if (!buttons.length) return
        e.preventDefault()
        const index = buttons.indexOf(document.activeElement as HTMLButtonElement)
        const next = e.key === 'ArrowRight' || e.key === 'ArrowDown'
        const start = next ? 0 : buttons.length - 1
        focusTarget(buttons[index < 0 ? start : (index + (next ? 1 : -1) + buttons.length) % buttons.length])
        if (track) noticeNavigation()
        return
      }
      const key = enabled && shortcutKey(e)
      if (!key) return
      const id = shortcutForKey(keys, key, group === 'servers')
      if (id === 'hints' && live) {
        e.preventDefault()
        toggle()
        return
      }
      const slot = id ? slots.indexOf(id) : -1
      // Preparation and subroutine selection own the number row until
      // closed. Missing positions must never fall through to the hand.
      const area = preparing ? 'prepare' : group
      if (area && (slot >= 0 || (area !== 'subs' && area !== 'prepare'))) {
        e.preventDefault()
        if (area !== 'subs') cancel()
        if (!id || (area !== 'prepare' && prefix?.empty)) return
        const button = targets(table, area).find((b, i) => targetKey(b, area, i) === id)
        if (!button) return
        focusTarget(button)
        button.click()
        return
      }
      if (!id) return
      if (id === 'log') {
        e.preventDefault()
        open('log')
        return
      }
      const repeatBasic = disabled && ((id === 'credit' && board.repeatOffer?.kind === 'credit') ||
        (id === 'removeTag' && board.repeatOffer?.kind === 'remove-tag'))
      if (!live || (!repeatBasic && (disabled || ((!playing || preparing) && !waitingKeys.includes(id))))) return
      if (group === 'subs' && id === 'subs') return cancel()
      if (id === 'servers' || id === 'board' || id === 'actions' || id === 'subs') {
        e.preventDefault()
        const buttons = targets(table, id)
        setPrefix({ area: id, empty: !buttons.length })
        const hq = id === 'servers' && buttons.find(b => b.closest('[data-site=hq]'))
        focusTarget(hq || buttons[0] || table.querySelector<HTMLElement>('.task:not([hidden]), .discardHand'))
        return
      }
      if (slot >= 0) {
        const button = hand(table)[slot]
        if (!button || !available(button)) return
        e.preventDefault()
        focusTarget(button)
        // Reviewing a hand card never spends a click, even with one-click plays on.
        if (board.discard) button.click()
        else select(v[v.side].hand[slot])
        return
      }
      const button = [...table.querySelectorAll<HTMLButtonElement>('button[data-shortcut="' + id + '"]')].find(available)
      if (!button) return
      e.preventDefault()
      if (id === 'prepare') focusTarget(button)
      button.click()
    },
    clicked(e: MouseEvent) {
      if (group === 'subs' && e.target instanceof Element && e.target.closest(locations.subs)) return
      cancel()
    },
  })
  useLayoutEffect(() => {
    const { keysDown, clicked } = events
    window.addEventListener('keydown', keysDown)
    window.addEventListener('blur', cancel)
    window.addEventListener('click', clicked, true)
    return () => {
      window.removeEventListener('keydown', keysDown)
      window.removeEventListener('blur', cancel)
      window.removeEventListener('click', clicked, true)
    }
  }, [events, cancel])
  const binding = useCallback((id?: Shortcut) => id && enabled && keys[id] ? keys[id] : undefined, [enabled, keys])
  const button = useCallback((id?: Shortcut) => ({ 'data-shortcut': id, 'aria-keyshortcuts': binding(id) }), [binding])
  return useShallowStable({ keys, bind, enabled, enable, binding, button, hints, toggle: events.toggle, group, empty: prefix?.empty, live, preparing, setPreparing,
    hintKey: navigated && !show && !group && !preparing ? binding('hints') : undefined })
}

export type TableShortcuts = ReturnType<typeof useTableShortcuts>
