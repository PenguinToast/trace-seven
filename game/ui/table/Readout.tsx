import { catalogKey } from '../i18n/messages.ts'
import type { NativeDisabled } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useId, useLayoutEffect, useRef, type ComponentProps, type ReactNode } from 'react'
import { Icon, type IconName } from '../icons.tsx'
import { paneBounds } from '../paneBounds.ts'
import './readout.css'

type Props = Pick<ComponentProps<'button'>, 'className' | 'children' | 'role' | 'tabIndex' |
  'aria-checked' | 'aria-pressed' | 'aria-label' | 'aria-describedby' | 'aria-haspopup'> & {
  disabled?: NativeDisabled
  'aria-disabled'?: NativeDisabled
  icon?: IconName
  label: string
  localizedLabel?: boolean
  heading?: ReactNode
  help: ReactNode
  onTipChange?: (visible: boolean) => void
  open?: () => void
  passive?: boolean
  preferAbove?: boolean
  placeTip?: typeof place
}

// The top layer escapes clipped, scrolling panels. Keep the
// tip touching the button so the pointer can move onto it to read.
function place(tip: HTMLElement, anchor: HTMLElement, preferAbove?: boolean) {
  // Keep the rest of the caption and its expanded receipt visible.
  preferAbove ??= !!anchor.closest('.matchEvents .eventLine')
  const rect = anchor.getBoundingClientRect()
  const { top, bottom, left, right } = rect
  const reader = anchor.closest('.choiceReader')?.getBoundingClientRect()
  const menu = anchor.closest('[role=menu]')
  const notice = anchor.closest('.logNotice')
  const standaloneTerm = anchor.matches('.lessonTerm') && !anchor.closest('dialog[open], .desk')
  const pane = reader || menu || notice || standaloneTerm || anchor.closest('.adminDesk, .matchArchive, .playerCard, .mp, .editor, .unavailableAction, .safehouse, .heistSheet, .heistSpot, .cardQuickMenu, .siteEdge, .pcToolbar')
    ? paneBounds(rect) : undefined
  // A modal already avoids hinges and safe areas. Its popovers enter
  // the top layer independently, so position them within the same pane.
  const dialog = pane ?? (anchor.closest('dialog[open]') ?? anchor.closest('.matchStats'))?.getBoundingClientRect()
  // The floating recap can sit across the hinge from its parent desk.
  const desk = notice ? undefined : anchor.closest('.desk')?.getBoundingClientRect()
  const style = getComputedStyle(document.documentElement)
  const edge = (side: string) => Math.max(8, parseFloat(style.getPropertyValue('--safe-' + side)) || 0)
  // On a foldable the desk occupies the right or lower display.
  let xMin = dialog?.left ?? (desk && matchMedia('(horizontal-viewport-segments: 2)').matches ? desk.left : edge('left'))
  let yMin = dialog?.top ?? (desk && matchMedia('(vertical-viewport-segments: 2)').matches ? desk.top : edge('top'))
  const xMax = dialog?.right ?? innerWidth - edge('right'), yMax = dialog?.bottom ?? innerHeight - edge('bottom')
  // Keep the players and objective readable while explaining a card or
  // action. The reading column can be beside them or stacked below.
  const column = reader ?? (!dialog && desk)
  if (preferAbove && column) {
    xMin = Math.max(xMin, column.left)
    const players = anchor.closest('.table')?.querySelector('.players')?.getBoundingClientRect()
    if (players && players.bottom <= top && players.right > column.left)
      yMin = Math.max(yMin, players.bottom)
  }
  tip.style.maxWidth = pane || preferAbove ? xMax - xMin + 'px' : ''
  tip.style.maxHeight = pane || preferAbove ? yMax - yMin + 'px' : ''
  let { width, height } = tip.getBoundingClientRect()
  const aboveSpace = top - yMin, belowSpace = yMax - bottom
  // Keep a lesson definition over the reading column. On a landscape
  // phone a right-aligned tip could cover the very ice it describes.
  // Reserve the action row below a raid receipt. A wide screen can show
  // the explanation beside the result while leaving the rewards readable.
  const receipt = anchor.closest('.raidReceipt')?.getBoundingClientRect()
  const above = (preferAbove && aboveSpace >= height) ||
    (desk && top - desk.top >= height + 8) ||
    (receipt && bottom + height > receipt.bottom && aboveSpace >= height) ||
    (belowSpace < height && belowSpace < aboveSpace)
  // On a short screen a longer definition can cover its own button.
  // If it fits alongside, keep the button clear and tappable to close.
  const beside = (menu || receipt || (preferAbove && !above) || Math.max(aboveSpace, belowSpace) < height) &&
    Math.max(left - xMin, xMax - right) >= width
  // A long breakdown can scroll without hiding its own toggle.
  if ((menu || preferAbove) && !beside && Math.max(aboveSpace, belowSpace) < height) {
    height = Math.max(aboveSpace, belowSpace)
    tip.style.maxHeight = height + 'px'
  }
  let y = beside ? (receipt ? bottom - height : (top + bottom - height) / 2) : above ? top - height : bottom
  // Touch needs no pointer path to the tip. Use spare space above the
  // lesson so the player can tap a second name without closing this one.
  if (desk && above && matchMedia('(any-hover: none)').matches) {
    const lessonTop = anchor.closest('.lessonText')?.getBoundingClientRect().top
    if (lessonTop !== undefined && lessonTop - desk.top >= height + 8) y = lessonTop - height
  }
  let x = beside ? (left - xMin >= width ? left - width : right) : Math.max(desk?.left ?? 0, right - width)
  // Leave the other menu choices tappable whenever the pane is tall enough.
  if (menu && !beside && matchMedia('(any-hover: none)').matches) {
    const box = menu.getBoundingClientRect()
    if (box.bottom + height <= yMax) y = box.bottom
    else if (box.top - height >= yMin) y = box.top - height
  }
  // On touch, leave both the spotlight and its highlighted action visible
  // if the pane has room. A mouse needs the tip adjacent to its anchor.
  const callout = anchor.closest('.heistCallout')
  if (callout && matchMedia('(any-hover: none)').matches) {
    const box = callout.getBoundingClientRect()
    const ring = callout.previousElementSibling!.getBoundingClientRect()
    const lower = Math.max(box.bottom, ring.bottom) + 6
    const upper = Math.min(box.top, ring.top) - height - 6
    if (lower + height <= yMax || upper >= yMin) {
      x = box.left + (box.width - width) / 2
      y = lower + height <= yMax && (upper < yMin || lower - bottom < top - upper - height) ? lower : upper
    }
  }
  tip.style.left = Math.max(xMin, Math.min(xMax - width, x)) + 'px'
  tip.style.top = Math.max(yMin, Math.min(yMax - height, y)) + 'px'
}

// Help is optional. A tap can precede the hover timer, and blur can follow
// native dismissal. Never let a lost popover cancel the button's action.
function setTipOpen(el: HTMLElement | null, open: boolean) {
  if (!el?.isConnected || el.popover == null || el.matches(':popover-open') === open) return
  if (open && !el.previousElementSibling?.getClientRects().length) return
  try {
    if (open) el.showPopover()
    else el.hidePopover()
  } catch (error) {
    // A focus or beforetoggle handler can invalidate the native transition.
    if (!(error instanceof DOMException && (error.name === 'InvalidStateError' || error.name === 'NotSupportedError'))) throw error
  }
}

// A counter opens its tip by default. A pile keeps its usual action on
// click or Enter. A stationary hold reads it without opening the pile.
// Inside an action, a passive span supports hover and hold. A sibling
// help button offers the same definitions by keyboard or a single tap.
export function Readout({ icon, label, localizedLabel, heading, help, onTipChange, open, passive, preferAbove, placeTip = place, children, ...button }: Props) {
  const { t } = useLanguage()
  const caption = localizedLabel ? label : t(catalogKey(label))
  const id = useId()
  const tip = useRef<HTMLSpanElement>(null)
  const tracking = useRef<AbortController | undefined>(undefined)
  const timer = useRef<number>(undefined)
  const press = useRef({ x: 0, y: 0, held: false })
  function cancel() {
    clearTimeout(timer.current)
    timer.current = undefined
  }
  useEffect(() => () => {
    cancel()
    tracking.current?.abort()
  }, [])
  // An opponent's move can change the explanation while it's open.
  useLayoutEffect(() => {
    const el = tip.current
    if (el?.matches(':popover-open'))
      placeTip(el, el.previousElementSibling as HTMLElement, preferAbove)
  }, [placeTip, preferAbove, caption, help])
  function hide() {
    cancel()
    setTipOpen(tip.current, false)
  }
  function show() {
    setTipOpen(tip.current, true)
  }
  const Anchor = passive ? 'span' : 'button'
  return <>
    <Anchor type={passive ? undefined : 'button'} aria-label={caption} popoverTarget={passive ? undefined : id}
      aria-haspopup={open && button['aria-pressed'] === undefined ? 'dialog' : undefined} {...button}
      aria-describedby={[button['aria-describedby'], id + '-help'].filter(Boolean).join(' ')}
      onPointerLeave={e => {
        if (e.pointerType === 'mouse' && !(e.relatedTarget instanceof Node && tip.current?.contains(e.relatedTarget))) hide()
      }}
      onFocus={e => { if (e.target.matches(':focus-visible')) show() }}
      onBlur={hide}
      onKeyDown={e => {
        const el = tip.current
        if (!el?.matches(':popover-open') || el.scrollHeight <= el.clientHeight) return
        if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
        e.preventDefault()
        e.stopPropagation()
        el.scrollTop += e.key === 'ArrowDown' ? 40 : -40
      }}
      onPointerDown={e => {
        cancel()
        press.current = { x: e.clientX, y: e.clientY, held: false }
        if (e.pointerType !== 'mouse' && e.isPrimary) {
          timer.current = window.setTimeout(() => {
            press.current.held = true
            show()
          }, 375)
        }
      }}
      onPointerMove={e => {
        // On touch WebKit, dismissing a dialog can send a synthetic mouse
        // move to the control underneath the last tap. Keep long-press help
        // on touch and allow hover when a mouse or trackpad is available.
        if (e.pointerType === 'mouse') {
          if (!e.buttons && matchMedia('(any-hover: hover)').matches)
            timer.current ??= window.setTimeout(show, 240)
        } else if (Math.hypot(e.clientX - press.current.x, e.clientY - press.current.y) > 10)
          cancel()
      }}
      onPointerUp={cancel}
      onPointerCancel={cancel}
      onContextMenu={e => e.preventDefault()}
      onClick={e => {
        if (button['aria-disabled']) e.stopPropagation()
        if (press.current.held && e.detail) {
          e.preventDefault()
          e.stopPropagation()
          press.current.held = false
          // A span isn't a native popover invoker. Touch release can
          // light-dismiss the definition we opened during the hold.
          if (passive) show()
        } else if (open) {
          e.preventDefault()
          hide()
          if (!button['aria-disabled']) open()
        }
      }}>
      {children}
    </Anchor>
    <span className="statTip" role="tooltip" ref={tip} id={id} popover="auto"
      onClick={e => e.stopPropagation()}
      onPointerLeave={e => {
        if (e.pointerType === 'mouse' && !(e.relatedTarget instanceof Node &&
          e.currentTarget.previousElementSibling?.contains(e.relatedTarget))) hide()
      }}
      onBeforeToggle={e => {
        onTipChange?.(e.newState === 'open')
        tracking.current?.abort()
        if (e.newState !== 'open') return
        // A popover under a stationary mouse can receive pointerleave
        // as soon as it moves into place, dismissing keyboard or touch help.
        e.currentTarget.style.visibility = 'hidden'
        const anchor = e.currentTarget.previousElementSibling as HTMLElement
        // A scroll can arrive before the deferred toggle event. Start
        // tracking now, and dismiss only when the anchor's panel moves.
        const { signal } = tracking.current = new AbortController()
        // WebKit can dismiss the parent dialog along with the popover.
        // A single Escape should leave the player on the same row.
        const panel = anchor.closest<HTMLElement>('[role=menu], dialog[open], .chatPanel, .matchEnd, .playerCard:has(.achievements, .pcArtEditor)')
        panel?.addEventListener('keydown', event => {
          if (event.key !== 'Escape' || event.isComposing) return
          event.preventDefault()
          event.stopPropagation()
          hide()
        }, { signal })
        window.addEventListener('resize', hide, { signal })
        // Tab can scroll before or after focus. Bring the anchor into view
        // and ignore queued scroll events while its position is unchanged.
        const focusedRow = (panel || anchor.closest('.siteEdge, .heistReport, .matchArchive, .playerCard, .unavailableAction')) && anchor.matches(':focus-visible')
        if (focusedRow) anchor.scrollIntoView({ block: 'nearest', inline: 'nearest' })
        const start = focusedRow && anchor.getBoundingClientRect()
        window.addEventListener('scroll', e => {
          if (!(e.target instanceof Node && e.target.contains(anchor))) return
          if (start) {
            const { x, y } = anchor.getBoundingClientRect()
            if (x === start.x && y === start.y) return
          }
          hide()
        }, { capture: true, signal })
      }}
      onToggle={e => {
        if (e.newState !== 'open' || !e.currentTarget.matches(':popover-open')) return
        placeTip(e.currentTarget, e.currentTarget.previousElementSibling as HTMLElement, preferAbove)
        e.currentTarget.style.visibility = ''
      }}>
      {heading !== false && <strong>{icon && <Icon name={icon} />}{heading ?? caption}</strong>}
      {/* A tool can wrap text even in a closed tooltip. When the control
          switches between rich and plain help (e.g. Rewind and Undo),
          replace the content element without disturbing the open popover. */}
      <span key={typeof help === 'string' ? 'plain' : 'rich'} id={id + '-help'}>
        {typeof help === 'string' ? t(catalogKey(help)) : help}
      </span>
    </span>
  </>
}
