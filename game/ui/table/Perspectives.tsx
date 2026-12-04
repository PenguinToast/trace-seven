import type { Tape } from '../../protocol.ts'
import { sideName } from '../playerName.ts'

// A one-sided grant allows switching seats without revealing deck order.
export function Perspectives({ value, choose, disabled, bothSides = true }: {
  value: Tape['perspective']
  choose: (view: Tape['perspective']) => void
  disabled: boolean
  bothSides?: boolean
}) {
  return <div className="perspectives" role="group" aria-label="Perspective">
    {(['corp', 'runner', 'omni'] as const).map(view => {
      const both = view === 'omni'
      if (both && !bothSides) return null
      const name = both ? 'Both' : sideName(view)
      return <button key={view} className={view} disabled={disabled} aria-pressed={value === view}
        aria-label={both ? 'Both sides' : name + ' view'}
        title={both ? 'Show both hands and deck order' : 'See what the ' + name + ' can see'}
        onClick={() => { if (view !== value) choose(view) }}>{name}</button>
    })}
  </div>
}
