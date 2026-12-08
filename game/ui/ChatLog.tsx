import { useLanguage } from './i18n/language.tsx'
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
  const { t } = useLanguage()
  const role = event.side && sideName(event.side)
  const action = event.joined ? 'joined as ' + (role ?? 'a spectator') : role ? 'left the ' + role + ' seat' : 'left'
  return <div className="chatEvent" data-joined={event.joined}>
    <span><bdi>@{event.name}</bdi> {t(action + '.')}</span>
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
  const { t } = useLanguage()
  const log = useRef<HTMLDivElement>(null)
  const following = useRef(true)
  const lastTop = useRef(0)
  function jump() {
    const el = log.current
    if (!el?.clientHeight || obscured(el)) return
    el.scrollTop = el.scrollHeight
    lastTop.current = el.scrollTop
    following.current = true
    if (latest !== undefined) read(latest)
  }
  useLayoutEffect(() => {
    if (own) following.current = true
  }, [latest, own])
  useLayoutEffect(() => {
    const el = log.current!
    const follow = () => { if (following.current) jump() }
    // The first observation runs after the divider and dialogs finish
    // layout. An earlier jump can deliver a scroll event after the panel
    // shrinks and look like the reader scrolled away from the bottom.
    const resize = new ResizeObserver(follow)
    resize.observe(el)
    // Font loading can rewrap messages without resizing the panel.
    for (const line of el.children) resize.observe(line)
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
        // Another message can arrive before the scroll event from jump().
        // Only a change in position can mean the reader moved away.
        if (!el.clientHeight || el.scrollTop === lastTop.current || obscured(el)) return
        lastTop.current = el.scrollTop
        following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 16
        if (following.current && latest !== undefined) read(latest)
      }}>
      {children}
    </div>
    {!!unread && <button className="chatJump" onClick={jump}>{t('{0} new', { 0: unread })} <Icon name="down" /></button>}
  </div>
}
