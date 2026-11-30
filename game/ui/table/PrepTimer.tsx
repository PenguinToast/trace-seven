import { jobTurns } from '../../heist/rules.ts'
import type { View } from '../../types.ts'
import './prepTimer.css'

// A round begins with the Corp. Keep the last segment lit until the
// Runner's turn actually ends, including any last-click breach.
export function PrepTimer({ view }: { view: View }) {
  const { turn, active, winner, reason } = view
  const prepTurns = jobTurns(view.heist!.job)
  const locked = reason === 'Lockdown'
  const final = turn === prepTurns && !winner
  const playing = active === 'runner' && !winner
  const text = locked ? 'Lockdown' : final && playing ? 'Final turn' : 'Turn ' + turn + '/' + prepTurns
  const deadline = 'Lockdown at the end of Runner turn ' + prepTurns
  return <span className="prepTimer" data-final={final || undefined} data-playing={playing || undefined}
    aria-live="polite" aria-atomic="true" title={winner ? undefined : deadline}>
    <svg viewBox="0 0 32 32" width="26" height="26" aria-hidden="true">
      {Array.from({ length: prepTurns }, (_, i) => <circle key={i} cx="16" cy="16" r="13.5"
        pathLength={prepTurns} strokeDasharray={'.86 ' + prepTurns}
        transform={'rotate(' + ((i + .07) * 360 / prepTurns - 90) + ' 16 16)'}
        data-spent={locked || i + 1 < turn || undefined}
        data-current={!locked && i + 1 === turn || undefined} />)}
      <path d={'M12.5 15v-2.5a3.5 3.5 0 0 1 7 0' + (locked ? 'V15' : '')} />
      <rect x="10.5" y="15" width="11" height="8" rx="1.5" />
      <path d="M16 18v2" />
    </svg>
    {text}
    {final && <span className="prepDeadline">{deadline}.</span>}
  </span>
}
