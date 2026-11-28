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
  const turn = v.decision === v.active && !v.run && v.phase !== 'mulligan'
  const server = v.servers.find((s) => s.id === v.run?.server)?.label
  const decision = turn ? seat + '’s turn' : 'Waiting for ' + seat
  const heading = paused ? 'Play paused' : name || decision
  const detail =
    paused ||
    (offline ? 'Offline · Seat reserved' : v.run
      ? [server, phase].filter(Boolean).join(' · ')
      : v.phase === 'mulligan'
      ? 'Opening hand'
      : v.window && v.phase !== 'action'
      ? phase
      : turn
      ? clicks + (clicks === 1 ? ' click left' : ' clicks left')
      : 'Resolving an effect')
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
