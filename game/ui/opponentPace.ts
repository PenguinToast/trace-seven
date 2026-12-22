import { useContext, useRef, useState } from 'react'
import { opponentPaceMode, type Snapshot } from '../protocol.ts'
import { boardCommand } from './client.ts'
import { AccountStorage, local, stored } from './storage.ts'

type Mode = NonNullable<ReturnType<typeof opponentPaceMode>>
const key = (player: string | null, mode: Mode) => `${player ?? 'guest'}.opponentSteps.${mode}`

// A new table inherits this preference. An open table (including after
// reconnect or switching devices) always follows its server snapshot.
export function defaultOpponentSteps(player: string | null, mode: Mode) {
  const saved = stored<unknown>(key(player, mode), null)
  return typeof saved === 'boolean' ? saved : mode === 'lessons'
}

export type OpponentPace = {
  busy: boolean
  next(): void
  set(enabled: boolean): void
}

export function useOpponentPace({ brief, opponentSteps }: Snapshot, live: boolean): OpponentPace | undefined {
  const player = useContext(AccountStorage)
  const sending = useRef(false)
  const [busy, setBusy] = useState(false)
  if (!live || !opponentSteps || brief.winner) return
  async function send(enabled?: boolean) {
    if (sending.current) return
    sending.current = true
    setBusy(true)
    try {
      if (enabled === undefined) {
        if (opponentSteps === 'paused') await boardCommand(brief, 'opponentNext')
      } else {
        await boardCommand(brief, 'opponentSteps', { enabled })
        const mode = opponentPaceMode(brief)
        if (mode) local.set(key(player, mode), String(enabled))
      }
    } finally {
      sending.current = false
      setBusy(false)
    }
  }
  return { busy, next: () => send(), set: send }
}
