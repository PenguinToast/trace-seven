import { opaque } from '../../engine/messageFormat.ts'
import { useLayoutEffect, useRef, useState } from 'react'
import { rival } from '../../protocol.ts'
import { Portrait } from '../account/Personalize.tsx'
import { playAlert } from '../audio.ts'
import { multiplayerAlerts } from '../audio/alerts.ts'
import type { Connection } from '../client.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import type { Navigation } from '../navigation.ts'
import { playerName, sideName } from '../playerName.ts'
import './roomJoinNotice.css'

// Stay mounted through navigation and the deal. Only an explicit return
// changes screens. Keep room IDs so names and destinations stay current.
export function RoomJoinNotice({ conn, nav }: { conn: Connection; nav: Navigation }) {
  const { t } = useLanguage()
  const { user, lobby, lobbySession, online } = conn
  const target = nav.route.page === 'lobby' ? nav.route.room : null
  const match = nav.route.page === 'table' ? nav.route.match : undefined
  const previous = useRef({ user, lobby, lobbySession, target })
  const [pending, setPending] = useState<string[]>([])
  useLayoutEffect(() => {
    const before = previous.current
    previous.current = { user, lobby, lobbySession, target }
    if (!online) return
    const { joins, sound } = multiplayerAlerts(before, previous.current)
    if (sound) void playAlert(sound)
    setPending(ids => {
      if (!joins.length && !ids.length) return ids
      const next = [...new Set([...ids, ...joins])].filter(id => {
        const r = lobby.rooms.find(room => room.id === id)
        return id !== target && r?.side && r.seats[rival(r.side)] && (!r.match || r.match !== match)
      })
      return !joins.length && next.length === ids.length ? ids : next
    })
  }, [user, lobby, lobbySession, online, target, match])

  const room = pending.length ? lobby.rooms.find(r => r.id === pending[0]) : undefined
  const side = room?.side && rival(room.side)
  const player = side && room.seats[side]
  const dismiss = () => setPending(ids => ids.filter(id => id !== room?.id))
  return <div role="status" aria-atomic="true">
    {online && room && player && <div key={room.id + room.chatId} className={'roomJoinNotice ' + side}>
      <span className="pcPortrait" aria-hidden="true">
        {player.portrait ? <Portrait name={player.portrait} /> : <Glyph name={side} />}
      </span>
      <div>
        <strong>{t('{player} joined as {side}', { player: opaque(playerName(player, t)), side: t(sideName(side)) })}</strong>
        <bdi title={room.title}>{room.title}</bdi>
      </div>
      <button type="button" className="roomJoinReturn" onClick={() => {
        dismiss()
        if (room.match) nav.watch(room.match)
        else nav.room(room.id)
      }}>{t('Return to room')}<Glyph name="arrow" /></button>
      <button type="button" className="bare" aria-label={t('Dismiss')} onClick={dismiss}><Glyph name="close" /></button>
    </div>}
  </div>
}
