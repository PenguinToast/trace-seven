import { serverName } from '../../heist/contacts.ts'
import type { BreachStop } from '../../heist/timing.ts'
import { Glyph } from '../icons.tsx'
import './objectiveRoute.css'

// An itinerary is indexed by visit, not server. Skyhook visits R&D twice.
export function ObjectiveRoute({ stops, progress, verb = 'Breach' }: {
  stops: readonly BreachStop[]
  progress: number
  verb?: string
}) {
  const names = stops.map(id => id === 'remote' ? 'a remote' : serverName(id))
  const next = names.slice(progress).join(', then ')
  return <span className="objectiveRoute" role="img"
    aria-label={progress + ' of ' + names.length + ' complete. ' + (next ? verb + ' ' + next : 'Objective met')}>
    {verb}
    {names.map((name, i) => <span key={i} className="routeStep"
      data-step={i < progress ? 'done' : i === progress ? 'current' : 'later'}>
      {i > 0 && <span className="routeLink" />}
      <span className="routeStop">{i < progress && <Glyph name="check" />}<span>{name}</span></span>
    </span>)}
  </span>
}
