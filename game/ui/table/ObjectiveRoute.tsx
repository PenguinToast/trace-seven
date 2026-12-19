import { catalogKey } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { raidServer } from './raidGoals.ts'
import type { BreachStop } from '../../heist/timing.ts'
import { displayKeywords, keywordText } from './keywordText.tsx'
import { Glyph } from '../icons.tsx'
import './objectiveRoute.css'

// An itinerary is indexed by visit, not server. Skyhook visits R&D twice.
export function ObjectiveRoute({ stops, progress, glossary, captions }: {
  stops: readonly BreachStop[]
  progress: number
  glossary?: boolean
  captions?: readonly string[]
}) {
  const language = useLanguage()
  const { t } = language
  const names = stops.map(id => raidServer(id, t))
  const labels = names.map((name, i) => captions?.[i] ? name + ' · ' + t(catalogKey(captions[i])) : name)
  const done = captions && labels.slice(0, progress).join(' → ')
  const next = labels.slice(progress).join(' → ')
  const steps = names.map((name, i) => (
    <span key={i} className="routeStep"
      data-step={i < progress ? 'done' : i === progress ? 'current' : 'later'}>
      {i > 0 && <span className="routeLink" />}
      <span className="routeStop">{i < progress && <Glyph name="check" />}
        <span>{glossary ? displayKeywords(name, undefined, language, undefined, true) : name}
          {captions?.[i] && <span className="routeCaption">{t(catalogKey(captions[i]))}</span>}
        </span>
      </span>
    </span>
  ))
  return <span className="objectiveRoute" role="img"
    aria-label={[progress + '/' + names.length, done && t('Complete') + ' · ' + done,
      next ? t('Breach') + ' ' + next : t('Objective met')].filter(Boolean).join(' · ')}>
    {glossary ? keywordText('Breach', undefined, true) : t('Breach')}
    {captions ? <span className="routeStops">{steps}</span> : steps}
  </span>
}
