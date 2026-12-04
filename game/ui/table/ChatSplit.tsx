import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { Glyph } from '../icons.tsx'
import { useStored } from '../storage.ts'

// Only the two scrolling bodies trade space. Keep both headers and the grip
// reachable, even when the current decision leaves room for only one body.
const header = 38, grip = 14, minLog = 52, minChat = 108
const initial = 42

export function ChatSplit({ dock, expanded, expand, children }: {
  dock: HTMLDivElement
  expanded: boolean
  expand: (open: boolean) => void
  children: ReactNode
}) {
  const [space, measure] = useState(0)
  const [saved, save] = useStored('matchLogShare', initial)
  // Remember an explicit collapse separately from the split. A short desk
  // can temporarily hide the log without changing either preference.
  const [collapsed, collapse] = useStored('matchLogCollapsed', false)
  const [drag, setDrag] = useState<number>()
  const handle = useRef<HTMLDivElement>(null)
  const start = useRef<{ y: number; offset: number; open: boolean }>(null)
  useLayoutEffect(() => {
    const streams = dock.parentElement!
    const update = () => measure(Math.max(0, streams.clientHeight - 2 * header - grip))
    const observer = new ResizeObserver(update)
    update()
    observer.observe(streams)
    return () => observer.disconnect()
  }, [dock])

  const split = space >= minLog + minChat
  const min = split ? minLog * 100 / space : 0
  const max = split ? 100 - minChat * 100 / space : 100
  const clamp = (n: number) => Math.max(min, Math.min(max, n))
  const share = drag ?? (collapsed ? 0 : saved)
  const log = !expanded ? 100 : !split || !share ? 0 : clamp(share)
  const size = expanded ? `calc(100% - ${header + Math.round(space * log / 100)}px)` : header + grip

  function reset() {
    save(initial)
    collapse(false)
    expand(true)
  }

  // Snap past half the minimum usable body. Remember a split on release,
  // never on each pointer move or when temporarily closing chat.
  function resize(value: number, preview = false) {
    const next = value <= 0 || value >= 100 ? value : split ? clamp(value) : value < 50 ? 0 : 100
    if (preview) setDrag(next)
    else if (next < 100 && split) {
      collapse(!next)
      if (next) save(next)
    }
    if (expanded !== (next < 100)) expand(next < 100)
  }
  function position(y: number) {
    return y <= minLog / 2 ? 0 : space - y <= minChat / 2 ? 100 : y * 100 / space
  }

  return <div className="chatRail" style={{ height: size }}
    data-dragging={drag !== undefined || undefined} data-log-hidden={!log || undefined}>
    {!log && <button className="bare expandLog" title="Expand match log" aria-label="Expand match log" onClick={() => {
      handle.current?.focus({ preventScroll: true })
      collapse(false)
      if (!split) expand(false)
    }}><Glyph name="chevron" /></button>}
    <div className="chatGrip" ref={handle} role="separator" tabIndex={0} aria-label="Resize match log and chat"
      aria-orientation="horizontal" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(log)}
      aria-valuetext={!log ? 'Match log collapsed' : !expanded ? 'Chat collapsed' : Math.round(log) + '% match log'}
      title="Drag to resize · Drag to an edge to collapse · Double-click to reset"
      onDoubleClick={reset}
      onPointerDown={e => {
        if (!e.isPrimary || e.button !== 0) return
        e.preventDefault()
        e.currentTarget.setPointerCapture(e.pointerId)
        e.currentTarget.focus({ preventScroll: true })
        start.current = { y: e.clientY, offset: e.clientY - space * log / 100, open: expanded }
      }}
      onPointerMove={e => {
        if (start.current && e.currentTarget.hasPointerCapture(e.pointerId))
          resize(position(e.clientY - start.current.offset), true)
      }}
      onPointerUp={e => {
        if (!start.current || !e.currentTarget.hasPointerCapture(e.pointerId)) return
        // Clicking a temporarily clamped divider must not save that limit.
        if (e.clientY !== start.current.y) resize(position(e.clientY - start.current.offset))
        else if (expanded !== start.current.open) expand(start.current.open)
        start.current = null
        setDrag(undefined)
      }}
      onLostPointerCapture={() => {
        if (start.current) expand(start.current.open)
        start.current = null
        setDrag(undefined)
      }}
      onKeyDown={e => {
        e.stopPropagation()
        if (e.key === 'Home') resize(0)
        else if (e.key === 'End') resize(100)
        else if (e.key === 'Enter') reset()
        else if (e.key === 'ArrowUp') resize(!split || log <= min ? 0 : Math.max(min, log - 5))
        else if (e.key === 'ArrowDown') resize(!split || log >= max ? 100 : Math.min(max, log + 5))
        else return
        e.preventDefault()
      }} />
    {children}
  </div>
}
