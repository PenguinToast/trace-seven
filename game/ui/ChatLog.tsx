import { useLayoutEffect, useRef, type ReactNode } from 'react'
import { Icon } from './icons.tsx'
import { obscured, watchVisibility } from './visibility.ts'

type Props = {
  label: string
  latest?: number
  own?: boolean
  unread: number
  read: (n: number) => void
  children: ReactNode
}

export function ChatLog({ label, latest, own, unread, read, children }: Props) {
  const log = useRef<HTMLDivElement>(null)
  const following = useRef(true)
  function jump() {
    const el = log.current
    if (!el?.clientHeight || obscured(el)) return
    el.scrollTop = el.scrollHeight
    following.current = true
    if (latest !== undefined) read(latest)
  }
  useLayoutEffect(() => {
    if (own) following.current = true
    const el = log.current!
    const follow = () => { if (following.current) jump() }
    follow()
    // Native dialogs begin with no height. Also account for the keyboard
    // opening, a rewind expanding, or a compact chat becoming a side panel.
    const resize = new ResizeObserver(follow)
    resize.observe(el)
    let covered = obscured(el)
    const stop = watchVisibility(() => {
      const hidden = obscured(el)
      if (covered && !hidden) follow()
      covered = hidden
    })
    return () => {
      resize.disconnect()
      stop()
    }
  }, [latest, own, read])

  return <div className="chatScroll">
    <div className="chatLines" role="log" aria-label={label} ref={log}
      onScroll={e => {
        const el = e.currentTarget
        if (!el.clientHeight || obscured(el)) return
        following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 16
        if (following.current && latest !== undefined) read(latest)
      }}>
      {children}
    </div>
    {!!unread && <button className="chatJump" onClick={jump}>{unread} new <Icon name="down" /></button>}
  </div>
}
