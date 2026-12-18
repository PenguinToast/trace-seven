import { useEffect, useEffectEvent, useMemo } from 'react'
import { roomVisitInterval } from '../../protocol.ts'
import { rpc, type Connection } from '../client.ts'
import { hasSeat } from './activity.ts'

// A connected socket can sit idle for hours. Renew public vacancies on
// actual use of the app, without sending the screen or the input itself.
export function useHostActivity({ lobby, online }: Connection) {
  const hosted = useMemo(() => lobby.rooms.filter(room => room.side && hasSeat(room)), [lobby.rooms])
  const hosting = hosted.length > 0
  const renew = useEffectEvent((now: number) => {
    if (!online) return false
    for (const room of hosted) {
      if (room.lastActiveAt !== undefined && now - room.lastActiveAt < roomVisitInterval) continue
      void rpc('roomActive', { room: room.id, openOnly: true }).catch(() => {})
    }
    return true
  })
  useEffect(() => {
    if (!hosting) return
    const listeners = new AbortController()
    let nextCheck = 0
    function active(event?: Event) {
      const now = Date.now()
      if (document.hidden || (event && !event.isTrusted) || now < nextCheck) return
      if (renew(now)) nextCheck = now + 60_000
    }
    active()
    for (const event of ['visibilitychange', 'pointerdown', 'pointermove', 'wheel', 'keydown', 'input'])
      document.addEventListener(event, active, { capture: true, passive: true, signal: listeners.signal })
    return () => listeners.abort()
  }, [hosting])
}
