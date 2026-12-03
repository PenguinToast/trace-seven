import { useLayoutEffect, useRef } from 'react'
import type { Connection } from '../client.ts'
import { playAlert } from '../audio.ts'
import { lobbyAlert } from './alerts.ts'

// Lives above the waiting room so an immediate deal can't swallow Ready.
export function useLobbyAlerts({ user, lobby, lobbySession, online }: Connection, target?: string) {
  const previous = useRef({ user, lobby, lobbySession, target })
  useLayoutEffect(() => {
    const old = previous.current
    previous.current = { user, lobby, lobbySession, target }
    if (!online) return
    const signal = lobbyAlert(old, previous.current)
    if (signal) void playAlert(signal)
  }, [user, lobby, lobbySession, online, target])
}
