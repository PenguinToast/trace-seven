import { useEffect, useRef, useState } from 'react'
import { gameTips, type GameTipId } from '../../gameTips.ts'

// Claim only when the player can use the tip. If play advances during
// the request, keep the claim for the next eligible decision at this table.
export function useGameTip(id: GameTipId, eligible: boolean, decision: string,
  claim?: (id: GameTipId) => Promise<boolean>) {
  const claims = useRef(new Map<GameTipId, Promise<boolean>>())
  const [shown, show] = useState<{ id: GameTipId; decision: string }>()
  useEffect(() => {
    show(old => old?.id === id && old.decision === decision ? old : undefined)
    if (!eligible || !claim) return
    let active = true
    const offer = () => {
      if (document.hidden) return
      const request = claims.current.get(id) ?? claim(id)
      claims.current.set(id, request)
      void request.then(first => {
        if (first && active && !document.hidden) {
          claims.current.set(id, Promise.resolve(false))
          show({ id, decision })
        }
      }, () => claims.current.delete(id))
    }
    offer()
    document.addEventListener('visibilitychange', offer)
    return () => {
      active = false
      document.removeEventListener('visibilitychange', offer)
    }
  }, [id, eligible, decision, claim])
  if (eligible && shown?.id === id && shown.decision === decision)
    return { ...gameTips[id], dismiss: () => show(undefined) }
}
