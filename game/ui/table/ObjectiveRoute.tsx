import { useLanguage } from '../i18n/language.tsx'
import { raidServer } from './raidGoals.ts'
import type { BreachStop } from '../../heist/timing.ts'
import { displayKeywords, keywordText } from './keywordText.tsx'
import { Glyph } from '../icons.tsx'
import './objectiveRoute.css'

// An itinerary is indexed by visit, not server. Skyhook visits R&D twice.
export function ObjectiveRoute({ stops, progress, glossary }: {
  stops: readonly BreachStop[]
  progress: number
  glossary?: boolean
}) {
  const language = useLanguage()
  const { t } = language
  const names = stops.map(id => raidServer(id, t))
  const next = names.slice(progress).join(' → ')
  return <span className="objectiveRoute" role="img"
    aria-label={progress + '/' + names.length + ' · ' + (next ? t('Breach') + ' ' + next : t('Objective met'))}>
    {glossary ? keywordText('Breach', undefined, true) : t('Breach')}
    {names.map((name, i) => <span key={i} className="routeStep"
      data-step={i < progress ? 'done' : i === progress ? 'current' : 'later'}>
      {i > 0 && <span className="routeLink" />}
      <span className="routeStop">{i < progress && <Glyph name="check" />}
        <span>{glossary ? displayKeywords(name, undefined, language, undefined, true) : name}</span>
      </span>
    </span>)}
  </span>
}
