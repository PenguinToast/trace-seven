import { useLanguage } from '../i18n/language.tsx'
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
  const { t } = useLanguage()
  const names = stops.map(id => t(id === 'remote' ? 'a remote' : serverName(id)))
  const next = names.slice(progress).join(' → ')
  return <span className="objectiveRoute" role="img"
    aria-label={progress + '/' + names.length + ' · ' + (next ? t(verb) + ' ' + next : t('Objective met'))}>
    {t(verb)}
    {names.map((name, i) => <span key={i} className="routeStep"
      data-step={i < progress ? 'done' : i === progress ? 'current' : 'later'}>
      {i > 0 && <span className="routeLink" />}
      <span className="routeStop">{i < progress && <Glyph name="check" />}<span>{name}</span></span>
    </span>)}
  </span>
}
