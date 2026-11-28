import { useEffect, useId, useRef, type ComponentProps } from 'react'
import { Icon, type IconName } from '../icons.tsx'

type Props = Pick<ComponentProps<'button'>, 'className' | 'children' | 'aria-label' | 'aria-describedby'> & {
  icon?: IconName
  label: string
  help: string
  open?: () => void
}

// The top layer escapes clipped, scrolling panels. Keep the
// tip touching the button so the pointer can move onto it to read.
function place(tip: HTMLElement, anchor: HTMLElement) {
  const { top, bottom, right } = anchor.getBoundingClientRect()
  const { width, height } = tip.getBoundingClientRect()
  const below = innerHeight - bottom
  // Keep a lesson definition over the reading column. On a landscape
  // phone a right-aligned tip could cover the very ice it describes.
  const desk = anchor.closest('.desk')?.getBoundingClientRect()
  const above = (desk && top - desk.top >= height + 8) || (below < height + 8 && below < top)
  const y = above ? top - height : bottom
  const x = Math.max(desk?.left ?? 0, right - width)
  tip.style.left = Math.max(8, Math.min(innerWidth - width - 8, x)) + 'px'
  tip.style.top = Math.max(8, Math.min(innerHeight - height - 8, y)) + 'px'
}

// A counter opens its tip by default. A pile keeps its usual action on
// click or Enter. A stationary hold reads it without opening the pile.
export function Readout({ icon, label, help, open, children, ...button }: Props) {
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
  function hide() {
    cancel()
    tip.current?.hidePopover()
  }
  function show() {
    const el = tip.current
    if (el?.previousElementSibling?.getClientRects().length) el.showPopover()
  }
  return <>
    <button type="button" aria-label={label} {...button} aria-describedby={[button['aria-describedby'], id + '-help'].filter(Boolean).join(' ')}
      popoverTarget={id} aria-haspopup={open ? 'dialog' : undefined}
      onPointerLeave={e => {
        if (e.pointerType === 'mouse' && !(e.relatedTarget instanceof Node && tip.current?.contains(e.relatedTarget))) hide()
      }}
      onFocus={e => { if (e.target.matches(':focus-visible')) show() }}
      onBlur={hide}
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
        // A new instruction can land beneath a stationary cursor.
        // Wait for a real hover before opening help over the next move.
        if (e.pointerType === 'mouse') {
          if (!e.buttons) timer.current ??= window.setTimeout(show, 240)
        } else if (Math.hypot(e.clientX - press.current.x, e.clientY - press.current.y) > 10)
          cancel()
      }}
      onPointerUp={cancel}
      onPointerCancel={cancel}
      onContextMenu={e => e.preventDefault()}
      onClick={e => {
        if (press.current.held && e.detail) {
          e.preventDefault()
          press.current.held = false
        } else if (open) {
          e.preventDefault()
          hide()
          open()
        }
      }}>
      {children}
    </button>
    <span className="statTip" role="tooltip" ref={tip} id={id} popover="auto"
      onPointerLeave={e => {
        if (e.pointerType === 'mouse' && !(e.relatedTarget instanceof Node &&
          e.currentTarget.previousElementSibling?.contains(e.relatedTarget))) hide()
      }}
      onToggle={e => {
        tracking.current?.abort()
        if (e.newState !== 'open') return
        const anchor = e.currentTarget.previousElementSibling as HTMLElement
        place(e.currentTarget, anchor)
        // Dismiss a fixed tip when its own panel moves, not when the
        // board pans to the next card behind it.
        const { signal } = tracking.current = new AbortController()
        window.addEventListener('resize', hide, { signal })
        window.addEventListener('scroll', e => {
          if (e.target instanceof Node && e.target.contains(anchor)) hide()
        }, { capture: true, signal })
      }}>
      <strong>{icon && <Icon name={icon} />}{label}</strong>
      <span id={id + '-help'}>{help}</span>
    </span>
  </>
}
