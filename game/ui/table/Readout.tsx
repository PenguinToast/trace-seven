import { useEffect, useId, useRef, type ComponentProps } from 'react'
import { Icon, type IconName } from '../icons.tsx'

type Props = Pick<ComponentProps<'button'>, 'className' | 'children' | 'aria-label' | 'aria-describedby'> & {
  icon?: IconName
  label: string
  help: string
  open?: () => void
}

// The top layer escapes the player's clipped, scrolling panel. Keep the
// tip touching the button so the pointer can move onto it to read.
function place(tip: HTMLElement, anchor: HTMLElement) {
  const { top, bottom, right } = anchor.getBoundingClientRect()
  const { width, height } = tip.getBoundingClientRect()
  const below = innerHeight - bottom
  const y = below >= height + 8 || below > top ? bottom : top - height
  tip.style.left = Math.max(8, Math.min(innerWidth - width - 8, right - width)) + 'px'
  tip.style.top = Math.max(8, Math.min(innerHeight - height - 8, y)) + 'px'
}

// A counter opens its tip by default. A pile keeps its usual action on
// click or Enter. A stationary hold reads it without opening the pile.
export function Readout({ icon, label, help, open, children, ...button }: Props) {
  const id = useId()
  const tip = useRef<HTMLDivElement>(null)
  const timer = useRef<number>(undefined)
  const press = useRef({ x: 0, y: 0, held: false })
  const cancel = () => clearTimeout(timer.current)
  useEffect(() => cancel, [])
  function hide() {
    cancel()
    tip.current?.hidePopover()
  }
  function show() {
    const el = tip.current
    if (el?.previousElementSibling?.getClientRects().length) el.showPopover()
  }
  return <>
    <button aria-label={label} {...button} aria-describedby={[button['aria-describedby'], id + '-help'].filter(Boolean).join(' ')}
      popoverTarget={id} aria-haspopup={open ? 'dialog' : undefined}
      onPointerEnter={e => {
        if (e.pointerType === 'mouse' && !e.buttons) {
          cancel()
          timer.current = window.setTimeout(show, 240)
        }
      }}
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
        if (e.pointerType !== 'mouse' && Math.hypot(e.clientX - press.current.x, e.clientY - press.current.y) > 10)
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
    <div className="statTip" role="tooltip" ref={tip} id={id} popover="auto"
      onPointerLeave={e => {
        if (e.pointerType === 'mouse' && !(e.relatedTarget instanceof Node &&
          e.currentTarget.previousElementSibling?.contains(e.relatedTarget))) hide()
      }}
      onToggle={e => {
        if (e.newState === 'open') place(e.currentTarget, e.currentTarget.previousElementSibling as HTMLElement)
      }}>
      <strong>{icon && <Icon name={icon} />}{label}</strong>
      <span id={id + '-help'}>{help}</span>
    </div>
  </>
}
