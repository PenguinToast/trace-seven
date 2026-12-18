import { useEffect, type ComponentType, type CSSProperties } from 'react'
import type { View } from '../../types.ts'
import type { TableAnimations } from '../../protocol.ts'
import type { Finale } from './boundaryPolicy.ts'
import { DiveWin } from './FinalePrint.tsx'
import { BoreholeWin } from './BoreholeWin.tsx'
import { JeitinhoWin } from './JeitinhoWin.tsx'
import { FlatlineWin } from './FlatlineWin.tsx'
import { ExhaustionWin } from './ExhaustionWin.tsx'
import './victoryStage.css'

export type VictoryView = { view: View; choices?: TableAnimations }
const scenes: Record<Finale, ComponentType<VictoryView>> = {
  superdeep_borehole: BoreholeWin,
  jeitinho: JeitinhoWin,
  flatline: FlatlineWin,
  deep_dive: DiveWin,
  exhaustion: ExhaustionWin,
}

// Live results inherit the receipt's clock and Skip. Forward replays and
// spectators have no receipt. Dismiss on input without capturing their controls.
export function VictoryStage({ finale, view, choices, ms, skip }: VictoryView & { finale: Finale; ms?: number; skip?: () => void }) {
  useEffect(() => {
    if (!skip || !ms) return
    const end = window.setTimeout(skip, ms)
    const events = ['pointerdown', 'keydown', 'visibilitychange'] as const
    for (const event of events) document.addEventListener(event, skip, true)
    return () => {
      window.clearTimeout(end)
      for (const event of events) document.removeEventListener(event, skip, true)
    }
  }, [ms, skip])

  const Scene = scenes[finale]
  return <div className="victoryStage" data-finale={finale} aria-hidden="true"
    style={ms ? { '--end-time': ms + 'ms' } as CSSProperties : undefined}>
    <Scene view={view} choices={choices} />
  </div>
}
