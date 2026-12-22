import { useContext, useRef, useState } from 'react'
import { opponentPaceMode, type Snapshot } from '../protocol.ts'
import { boardCommand } from './client.ts'
import { AccountStorage, local } from './storage.ts'
import { opponentPaceKey } from './pacePreference.ts'
import type { PlayerProfile } from './account/player.tsx'

export type OpponentPace = {
  busy: boolean
  shouldOffer?: boolean
  next(): void
  set(enabled: boolean): Promise<void>
}

// New deals inherit a preference. Open games follow their own snapshot,
// even after another match or device changes the default.
export function useOpponentPace({ brief, opponentSteps }: Snapshot, live: boolean,
  profile: Pick<PlayerProfile, 'soloSteps' | 'setSoloSteps'>): OpponentPace | undefined {
  const player = useContext(AccountStorage)
  const sending = useRef(false)
  const [busy, setBusy] = useState(false)
  if (!live || !opponentSteps || brief.winner) return
  const mode = opponentPaceMode(brief)
  async function send(enabled?: boolean) {
    if (sending.current) return
    sending.current = true
    setBusy(true)
    try {
      if (enabled === undefined) {
        if (opponentSteps === 'paused') await boardCommand(brief, 'opponentNext')
      } else {
        if (enabled !== (opponentSteps !== 'auto')) await boardCommand(brief, 'opponentSteps', { enabled })
        if (mode === 'solo') profile.setSoloSteps(enabled)
        if (mode === 'lessons') local.set(opponentPaceKey(player, mode), String(enabled))
      }
    } finally {
      sending.current = false
      setBusy(false)
    }
  }
  const shouldOffer = mode === 'solo' && opponentSteps === 'auto' && profile.soloSteps === undefined
  return { busy, shouldOffer, next: () => send(), set: send }
}
