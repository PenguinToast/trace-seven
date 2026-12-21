import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { Glyph } from '../icons.tsx'
import { useStored } from '../storage.ts'
import { feedMotion, followPanel } from './panelMotion.ts'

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
  const { t } = useLanguage()
  const [space, measure] = useState(0)
  const [saved, save] = useStored('matchLogShare', initial)
  // Remember an explicit collapse separately from the split. A short desk
  // can temporarily hide the log without changing either preference.
  const [collapsed, collapse] = useStored('matchLogCollapsed', false)
  const [drag, setDrag] = useState<number>()
  const handle = useRef<HTMLDivElement>(null)
  const start = useRef<{ pointerId: number; y: number; offset: number; open: boolean }>(null)
  useLayoutEffect(() => {
    const streams = dock.parentElement!
    const rail = handle.current!.parentElement!
    const slide = feedMotion()
    let top = rail.offsetTop, height = rail.offsetHeight
    const update = () => measure(Math.max(0, streams.clientHeight - 2 * header - grip))
    const resize = () => {
      const y = rail.offsetTop, h = rail.offsetHeight
      if (y === top && h === height) return
      // Move the lower clip with the decision. The header follows
      // the divider, which travels only the log's share of the change.
      slide(rail, top - y + height - h)
      slide(handle.current!, h - height)
      slide(rail.querySelector<HTMLElement>('.talk')!, h - height)
      // When reading history the messages follow the header. At the
      // newest end they travel with the composer at the opposite edge.
      for (const el of rail.querySelectorAll<HTMLElement>('.chatBody > *')) {
        if (!el.querySelector('.chatLines[data-reading]')) slide(el, height - h)
      }
      top = y
      height = h
    }
    const stop = followPanel(rail, resize)
    const observer = new ResizeObserver(() => {
      update()
      resize()
    })
    update()
    observer.observe(streams)
    observer.observe(rail)
    return () => {
      stop?.()
      observer.disconnect()
    }
  }, [dock])

  const split = space >= minLog + minChat
  const min = split ? minLog * 100 / space : 0
  const max = split ? 100 - minChat * 100 / space : 100
  const clamp = (n: number) => Math.max(min, Math.min(max, n))
  const share = drag ?? (collapsed ? 0 : saved)
  const log = !expanded || drag === 100 ? 100 : !split || !share ? 0 : clamp(share)
  // Apply the preferred split and its limits in the same layout as the
  // decision. The observer also updates the accessible divider range.
  const size = log === 100 ? header + grip
    : !log ? `calc(100% - ${header}px)`
    : `clamp(${header + grip + minChat}px, 100% - ${header}px - (100% - ${2 * header + grip}px) * ${share / 100}, 100% - ${header + minLog}px)`

  function reset() {
    save(initial)
    collapse(false)
    expand(true)
  }

  // Snap past half the minimum usable body. Remember a split on release,
  // never on each pointer move or when temporarily closing chat.
  function resize(value: number, preview = false) {
    const next = value <= 0 || value >= 100 ? value : split ? clamp(value) : value < 50 ? 0 : 100
    if (preview) {
      // Keep the conversation mounted until release so reversing or
      // canceling a collapse preserves the reader's place and unread count.
      setDrag(next)
      if (!expanded && next < 100) expand(true)
      return
    }
    if (next < 100 && split) {
      collapse(!next)
      if (next) save(next)
    }
    if (expanded !== (next < 100)) expand(next < 100)
  }
  function position(y: number) {
    return y <= minLog / 2 ? 0 : space - y <= minChat / 2 ? 100 : y * 100 / space
  }
  function cancel() {
    const before = start.current
    if (!before) return
    start.current = null
    if (handle.current?.hasPointerCapture(before.pointerId)) handle.current.releasePointerCapture(before.pointerId)
    if (expanded !== before.open) expand(before.open)
    setDrag(undefined)
  }

  // The log header stays put while the chat rail travels.
  const expandLog = !log && (
    <button className="bare expandLog" title={t('Expand match log')} aria-label={t('Expand match log')} onClick={() => {
      handle.current?.focus({ preventScroll: true })
      collapse(false)
      if (!split) expand(false)
    }}><Glyph name="chevron" /></button>
  )
  const rail = <div className="chatRail" style={{ height: size }}
    data-dragging={drag !== undefined || undefined} data-log-hidden={!log || undefined}
    data-chat-hidden={drag === 100 || undefined}>
    <div className="chatGrip" ref={handle} role="separator" tabIndex={0} aria-label={t('Resize match log and chat')}
      aria-orientation="horizontal" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(log)}
      aria-valuetext={!log ? t('Match log collapsed') : log === 100 ? t('Chat collapsed')
        : t('{0}% match log', { 0: Math.round(log) })}
      title={t('Drag to resize · Drag to an edge to collapse · Escape to cancel · Double-click to reset')}
      onDoubleClick={reset}
      onPointerDown={e => {
        if (!e.isPrimary || e.button !== 0 || start.current) return
        e.preventDefault()
        e.currentTarget.setPointerCapture(e.pointerId)
        e.currentTarget.focus({ preventScroll: true })
        start.current = { pointerId: e.pointerId, y: e.clientY, offset: e.clientY - space * log / 100, open: expanded }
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
      onLostPointerCapture={cancel}
      onBlur={cancel}
      onKeyDown={e => {
        e.stopPropagation()
        if (start.current) {
          if (e.key !== 'Escape') return
          cancel()
        } else if (e.key === 'Home') resize(0)
        else if (e.key === 'End') resize(100)
        else if (e.key === 'Enter') reset()
        else if (e.key === 'ArrowUp') resize(!split || log <= min ? 0 : Math.max(min, log - 5))
        else if (e.key === 'ArrowDown') resize(!split || log >= max ? 100 : Math.min(max, log + 5))
        else return
        e.preventDefault()
      }} />
    {children}
  </div>
  return <>{expandLog}{rail}</>
}
