import type { View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { capitalize } from './presentation.ts'

// Use only public state. A nested effect can switch between an action and
// several private choices without changing whose turn it is.
export function OpponentStatus({ view: v, phase, paused, name, offline }: {
  view: View
  phase: string
  paused?: string
  name?: string
  offline?: boolean
}) {
  const seat = capitalize(v.decision)
  const clicks = v[v.decision].clicks
  const turn = v.decision === v.active && !v.run && v.phase === 'action'
  const server = v.servers.find((s) => s.id === v.run?.server)?.label
  const decision = turn ? seat + '’s turn' : 'Waiting for ' + seat
  const heading = paused ? 'Play paused' : name || decision
  const activity = turn && clicks ? clicks + (clicks === 1 ? ' click left' : ' clicks left')
    : turn ? 'After the last click'
    : v.phase === 'mulligan' ? 'Keep or redraw'
    : v.phase === 'choice' ? 'Resolving a choice'
    : v.phase === 'access' ? 'Accessing a card'
    : phase
  const detail = paused || (offline ? 'Offline · Seat reserved' : [server, activity].filter(Boolean).join(' · '))
  return (
    <div className="opponentStatus" role="status" aria-atomic="true">
      <span className="statusLight" aria-hidden="true">
        {paused || offline ? (
          <Glyph name="pause" />
        ) : (
          <>
            <i />
            <i />
            <i />
          </>
        )}
      </span>
      <div>
        <strong>{heading}</strong>
        <span>{name && !paused && !offline && decision + ' · '}{detail}</span>
      </div>
    </div>
  )
}
