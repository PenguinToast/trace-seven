import { display } from '../i18n/slots.ts'
import { catalogKey, type Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { winCondition } from '../../outcomes.ts'
import type { ReactNode } from 'react'
import type { Chapter } from '../../story/index.ts'
import type { MissionId, MissionView } from '../../types.ts'
import { goal as g, receiptRoute } from '../../story/setup.ts'
import { ObjectiveRoute } from '../table/ObjectiveRoute.tsx'
import { Glyph } from '../icons.tsx'
import { keywordText } from '../table/keywordText.tsx'
import { LessonText, useLessonNames } from '../table/LessonText.tsx'

const milestones: Record<MissionId, string> = {
  theft: 'First points stolen',
  receipt: 'Beto’s call recovered',
  terms: 'Beto’s rescuer is on the line',
  license: 'The doctor answers',
  line: 'Luz keeps her memories',
  vault: 'Luz is safe in her new server',
  clinic: 'Luz is safe in her new server',
  photo: 'Iara’s test recordings recovered',
  fraud: 'Célia’s master tape saved',
  envelopes: 'Luz controls her own body',
  ballots: 'Iara takes over',
  renew: 'Master tape erased',
  seal: 'Twenty pairs approved',
}

export function milestone(mission: MissionId, reason?: string) {
  if (winCondition(reason) === 'flatline') {
    if (mission === 'fraud') return 'Tape saved · Iara’s signal lost'
    if (mission === 'ballots') return 'Iara takes over · Luz is unconscious'
  }
  return milestones[mission]
}

export const protagonist = (chapter: Chapter, t: Translate) => t(chapter.side === 'runner' ? 'Iara' : 'Célia')
export const pointOfView = (chapter: Chapter, t: Translate) =>
  protagonist(chapter, t) + ' · ' + t(chapter.side === 'runner' ? 'Runner' : 'Corp')

export function MissionStory({ chapter, journal }: { chapter: Chapter; journal?: boolean }) {
  const { t } = useLanguage()
  const Heading = journal ? 'h3' : 'h2'
  return (
    <div className="mission-story">
      <small>
        {t(journal ? '{player} vs. {opponent}' : 'Playing {player} vs. {opponent}', {
          player: display(pointOfView(chapter, t)),
          opponent: t(catalogKey(chapter.opponent)),
        })}
      </small>
      <Heading>{t(catalogKey(chapter.objective))}</Heading>
      {chapter.stakes && <p><LessonText>{chapter.stakes}</LessonText></p>}
    </div>
  )
}

// Only the headline lives in the opening cut. The persistent tracker and
// briefing carry the exact timing, alternate outcomes, and progress.
export const openingGoals: Record<MissionId, string> = {
  theft: 'Steal an agenda.',
  receipt: 'Breach HQ, then Archives.',
  terms: `Breach R&D in ${g.terms} different rounds.`,
  license: `Breach HQ. End untagged with ${g.license} agenda points.`,
  line: 'Score an agenda behind ice.',
  vault: `Defend HQ for ${g.defense} Runner turns.`,
  clinic: `Defend R&D for ${g.defense} Runner turns.`,
  photo: `Breach Archives with ${g.photo} cards in it.`,
  fraud: `Give ${g.fraud} tags and score an agenda.`,
  envelopes: `Steal or trash cards in ${g.envelopes} different remotes.`,
  ballots: `Score in ${g.ballots} different remotes.`,
  renew: `Breach all centrals and reach ${g.renew} agenda points.`,
  seal: `Protect Archives and score ${g.seal} agenda points.`,
}

const instructions: Record<MissionId, string> = {
  theft: 'Steal an agenda to earn your first points.',
  receipt: 'Breach HQ, then Archives, even if they’re empty.',
  terms: `Breach R&D ${g.terms} times. Only the first breach each round counts.`,
  license: `Breach HQ on your turn. End that turn with no tags and at least ${g.license} agenda points. Points from earlier turns count.`,
  vault: `Defend HQ for ${g.defense} Runner turns. Three breaches of HQ, even in a single turn, cost you the match.`,
  clinic: `Defend R&D for ${g.defense} Runner turns. Three breaches of R&D, even in a single turn, cost you the match.`,
  line: 'Score any agenda in a remote server guarded by ice. The ice can be facedown.',
  photo: `Breach Archives. The Corp’s discard pile must have at least ${g.photo} cards when the breach starts. Facedown cards count.`,
  fraud: `Give the Runner ${g.fraud} tags and score an agenda, in either order. Removed tags still count.`,
  envelopes: `Access a card in the root of each of ${g.envelopes} different remotes. Steal or trash it during access for that remote to count.`,
  ballots: `Score an agenda in each of ${g.ballots} different remotes.`,
  renew: `By the end of Runner turn ${g.renewTurns}, reach ${g.renew} agenda points and breach HQ, R&D and Archives in any order.`,
  seal: `Reach ${g.seal} agenda points by the end of Corp turn ${g.sealTurns}. A third breach of Archives loses the match.`,
}

// Short lessons use the same win conditions as several story chapters.
// Name the part of the board a new player is trying to reach.
const lessonGoals: Partial<Record<MissionId, string>> = {
  receipt: 'Breach HQ (the Corp’s hand), then Archives (the Corp’s discard pile). Steal any agendas you find. Both breaches count even if you find none.',
  terms: `Breach R&D (the Corp’s deck) on ${g.terms} different turns. Accessing extra cards with Conduit still counts as one breach.`,
  line: 'Install an agenda in a new or existing remote server. Guard it with ice, advance it and score it. The ice can be facedown.',
  license: `Breach HQ (the Corp’s hand). Finish that turn with at least ${g.license} agenda points and no tags. Points you already had count.`,
}

const describeGoal = (id: MissionId, lesson?: boolean) =>
  lesson ? lessonGoals[id] ?? instructions[id] : instructions[id]

export function Orders({
  chapter,
  points,
  lesson,
}: {
  chapter: Pick<Chapter, 'mission' | 'fullGame'> & Partial<Pick<Chapter, 'side'>>
  points: number
  lesson?: boolean
}) {
  const { t } = useLanguage()
  if (chapter.fullGame)
    return (
      <div className="orders">
        <p>{t('Full game')} · <LessonText values={{ n: points }}>{chapter.side === 'runner'
          ? 'Steal {n} agenda points before your opponent.'
          : 'Score {n} agenda points before your opponent.'}</LessonText></p>
        <span>
          <LessonText>The Corp also wins if the Runner flatlines. The Runner wins if the Corp must draw from an empty R&amp;D.</LessonText>
        </span>
      </div>
    )
  return (
    <div className="orders">
      <p><LessonText>{describeGoal(chapter.mission, lesson)}</LessonText></p>
      <span><LessonText values={{ n: points }}>{lesson
        ? 'This goal can end the lesson before either player reaches {n} agenda points.'
        : 'Win this way or by the usual rules, such as reaching {n} agenda points.'}</LessonText></span>
    </div>
  )
}

export function FullGame({ turn, details, chapter }: { turn: number; details: () => void; chapter: Chapter }) {
  const { t } = useLanguage()
  return (
    <button className="objectiveTrack" onClick={details} aria-haspopup="dialog" title={t(catalogKey(chapter.objective))}>
      <span className="objectiveHead">
        <span><Glyph name="diamond" /> {t('Full game')}</span>
        <span>{turn ? t('Turn') + ' ' + turn : t('Setup')}</span>
      </span>
      <span className="objectiveBody">
        <strong>{t(catalogKey(chapter.title))}</strong>
      </span>
    </button>
  )
}

type Check = { text: string; amount?: string; checked?: boolean; state?: 'met' | 'danger' }
function progress({ id, progress: [a, b, c, d] }: MissionView, campaign: boolean): { title: ReactNode; checks: Check[] } {
  const flag = (text: string, done: number | boolean): Check => ({
    text,
    checked: !!done,
    state: done ? 'met' : undefined,
  })
  const count = (text: string, n: number, to: number): Check => ({
    text, amount: n + '/' + to,
    state: n >= to ? 'met' : undefined,
  })
  const risk = (n: number): Check => ({
    text: 'breaches', amount: n + '/' + g.breaches,
    state: n ? 'danger' : undefined,
  })
  switch (id) {
    case 'theft':
      return { title: 'Steal an agenda', checks: [flag('First points', a > 0)] }
    case 'receipt':
      return {
        title: <ObjectiveRoute stops={receiptRoute} progress={a} glossary captions={campaign ? ['Number', 'Audio'] : undefined} />,
        checks: [],
      }
    case 'terms':
      return {
        title: b ? (campaign ? 'R&D breached this round' : 'R&D breached this turn') : 'Breach R&D',
        checks: [count(campaign ? 'readings' : 'turns', a, g.terms)],
      }
    case 'license':
      return {
        title: campaign || b ? 'Finish with no tags' : 'Breach HQ',
        checks: [
          count('agenda points', a, g.license),
          flag('HQ', b),
          { text: c === 1 ? 'tag' : 'tags', amount: String(c), state: c ? 'danger' : 'met' },
        ],
      }
    case 'line':
      return { title: 'Score behind ice', checks: [flag('Agenda', a)] }
    case 'vault':
    case 'clinic':
      return {
        title: id === 'vault' ? 'Protect HQ' : 'Protect R&D',
        checks: [count('turns', a, g.defense), risk(b)],
      }
    case 'photo':
      return {
        title: a >= g.photo ? 'Breach Archives' : 'Fill Archives, then breach',
        checks: [count('cards', a, g.photo)],
      }
    case 'fraud':
      return { title: 'Tag the Runner & score', checks: [count('tags', a, g.fraud), flag('Score', b)] }
    case 'envelopes':
      return { title: 'Steal or trash on access', checks: [count('remotes', a, g.envelopes)] }
    case 'ballots':
      return { title: 'Score agendas', checks: [count('remotes', a, g.ballots)] }
    case 'renew':
      return {
        title: 'Breach all centrals',
        checks: [flag('HQ', a), flag('R&D', b), flag('Archives', c), count('agenda points', d, g.renew)],
      }
    case 'seal':
      return { title: 'Score & protect Archives', checks: [count('agenda points', a, g.seal), risk(b)] }
  }
}

export function Tracker({
  mission,
  campaign,
  lesson,
  turn,
  details,
}: {
  mission: MissionView
  campaign: boolean
  lesson: boolean
  turn: number
  details: () => void
}) {
  const { t } = useLanguage()
  const names = useLessonNames()
  const { title, checks } = progress(mission, campaign)
  const limit = mission.id === 'seal' ? g.sealTurns : mission.id === 'renew' ? g.renewTurns : undefined
  return (
    <button
      className="objectiveTrack"
      data-show-progress={lesson && checks.length === 1 || undefined}
      onClick={details}
      aria-haspopup="dialog"
      aria-description={names(t(catalogKey(describeGoal(mission.id, lesson))))}
    >
      <span className="objectiveHead">
        <span><Glyph name="diamond" /> {t(lesson ? 'Lesson goal' : 'Objective')}</span>
        <span className={limit && turn >= limit - 1 ? 'danger' : ''}>
          {turn ? t('Turn') + ' ' + turn + (limit ? '/' + limit : '') : t('Setup')}
        </span>
      </span>
      <span className="objectiveBody" aria-live="polite" aria-atomic="true">
        {typeof title === 'string' ? <strong>{keywordText(title, undefined, true)}</strong> : title}
        {checks.length > 0 && <span className="checks">
          {checks.map(({ text, amount, checked, state }) => (
            <span key={text + (amount ?? '') + (state ?? '')} className={state}>
              {checked !== undefined && (
                <span role="img" aria-label={t(checked ? 'Complete' : 'Incomplete')}>
                  <Glyph name={checked ? 'check' : 'outlineDiamond'} />{' '}
                </span>
              )}
              {amount && amount + ' '}{keywordText(text, undefined, true)}
            </span>
          ))}
        </span>}
      </span>
    </button>
  )
}
