import { createContext, useContext, useLayoutEffect, useRef, type ReactNode } from 'react'
import type { ChatEvent, ChatLine } from '../protocol.ts'
import { sideName } from './playerName.ts'
import { Icon } from './icons.tsx'
import { obscured, watchVisibility } from './visibility.ts'

export type ChatActivity = ChatEvent & { key: string }
export const ChatEvents = createContext<ChatActivity[]>([])

// Presence belongs to this session. Only real messages own sequence numbers,
// drive unread badges or produce previews. Keep the server's message order.
export function useChatTimeline(id: string | undefined, lines: ChatLine[]) {
  const events = useContext(ChatEvents)
  const notices = id ? events.filter(e => (e.match ?? e.room) === id) : []
  const entries: (ChatLine | ChatActivity)[] = []
  let i = 0
  for (const line of lines) {
    while (i < notices.length && notices[i].at <= line.at) entries.push(notices[i++])
    entries.push(line)
  }
  entries.push(...notices.slice(i))
  return { entries, activity: notices.at(-1)?.key }
}

export function ChatEventLine({ event }: { event: ChatEvent }) {
  const role = event.side && sideName(event.side)
  const action = event.joined ? 'joined as ' + (role ?? 'a spectator') : role ? 'left the ' + role + ' seat' : 'left'
  return <div className="chatEvent" data-joined={event.joined}>
    <span><bdi>@{event.name}</bdi> {action}.</span>
  </div>
}

type Props = {
  label: string
  latest?: number
  activity?: string
  own?: boolean
  unread: number
  read: (n: number) => void
  children: ReactNode
}

export function ChatLog({ label, latest, activity, own, unread, read, children }: Props) {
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
  }, [latest, own])
  useLayoutEffect(() => {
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
  }, [latest, activity, read])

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
