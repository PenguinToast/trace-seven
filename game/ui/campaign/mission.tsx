import type { Chapter } from '../../story/index.ts'
import type { MissionId, MissionView } from '../../types.ts'
import { goal as g } from '../../story/setup.ts'
import { Glyph } from '../icons.tsx'
import { LessonText } from '../table/LessonText.tsx'

const milestones: Record<MissionId, string> = {
  receipt: 'Beto’s call recovered',
  terms: 'Live contact made',
  license: 'Dr. Vale reached',
  line: 'Wipe halted',
  vault: 'Luz made it',
  clinic: 'Luz made it',
  photo: 'Trials recovered',
  fraud: 'Master tape saved',
  envelopes: 'Vendor locked out',
  ballots: 'Iara takes over',
  renew: 'Master tape erased',
  seal: 'New crew approved',
}

export function milestone(mission: MissionId, reason?: string) {
  if (reason === 'Flatline') {
    if (mission === 'fraud') return 'Tape saved · Iara’s signal lost'
    if (mission === 'ballots') return 'Iara takes over · Luz is unconscious'
  }
  return milestones[mission]
}

export const pointOfView = (chapter: Chapter) => (chapter.side === 'runner' ? 'Iara · Runner' : 'Célia · Corp')

export function MissionStory({ chapter, journal }: { chapter: Chapter; journal?: boolean }) {
  const Heading = journal ? 'h3' : 'h2'
  return (
    <div className="mission-story">
      <small>
        {!journal && 'Playing '}{pointOfView(chapter)} vs. {chapter.opponent}
      </small>
      <Heading>{chapter.objective}</Heading>
      {chapter.stakes && <p>{chapter.stakes}</p>}
    </div>
  )
}

const instructions: Record<MissionId, string> = {
  receipt: 'Breach HQ, then Archives. Empty servers count.',
  terms: `Breach R&D in ${g.terms} different rounds.`,
  license: `Breach HQ and end that Runner turn with no tags and at least ${g.license} agenda points. Earlier points count.`,
  vault: `Defend HQ for ${g.defense} Runner turns. Three breaches of HQ, even in a single turn, cost you the match.`,
  clinic: `Defend R&D for ${g.defense} Runner turns. Three breaches of R&D, even in a single turn, cost you the match.`,
  line: 'Score an agenda in a remote guarded by ice. Facedown ice counts.',
  photo: `Breach Archives. The Corp’s discard pile must have at least ${g.photo} cards when the breach starts. Facedown cards count.`,
  fraud: `Give the Runner ${g.fraud} tags and score an agenda, in either order. Removed tags still count.`,
  envelopes: `Access a card in the root of each of ${g.envelopes} different remotes. Steal or trash it during access for that remote to count.`,
  ballots: `Score an agenda in each of ${g.ballots} different remotes.`,
  renew: `By the end of Runner turn ${g.renewTurns}, reach ${g.renew} agenda points and breach HQ, R&D and Archives in any order.`,
  seal: `Reach ${g.seal} agenda points by the end of Corp turn ${g.sealTurns}. A third breach of Archives loses the match.`,
}

export function Orders({
  chapter,
  points,
}: {
  chapter: Pick<Chapter, 'mission' | 'fullGame'> & Partial<Pick<Chapter, 'side'>>
  points: number
}) {
  if (chapter.fullGame)
    return (
      <div className="orders">
        <p>Full game · <LessonText>{(chapter.side === 'runner' ? 'Steal' : 'Score') + ' ' + points + ' agenda points before your opponent.'}</LessonText></p>
        <span>
          <LessonText>No story cutoff. The Corp also wins on a flatline. The Runner wins if the Corp must draw from an empty R&amp;D.</LessonText>
        </span>
      </div>
    )
  return (
    <div className="orders">
      <p><LessonText>{instructions[chapter.mission]}</LessonText></p>
      <span>Usual win conditions apply, including {points} <LessonText>agenda points</LessonText>.</span>
    </div>
  )
}

export function FullGame({ turn, details, chapter }: { turn: number; details: () => void; chapter: Chapter }) {
  return (
    <button className="objectiveTrack" onClick={details} aria-haspopup="dialog" title={chapter.objective}>
      <span className="objectiveHead">
        <span><Glyph name="diamond" /> Full game</span>
        <span>{turn ? 'Turn ' + turn : 'Setup'}</span>
      </span>
      <span className="objectiveBody">
        <strong>{chapter.title}</strong>
      </span>
    </button>
  )
}

type Check = { text: string; checked?: boolean; state?: 'met' | 'danger' }
function progress({ id, progress: [a, b, c, d] }: MissionView): { title: string; checks: Check[] } {
  const flag = (text: string, done: number | boolean): Check => ({
    text,
    checked: !!done,
    state: done ? 'met' : undefined,
  })
  const count = (text: string, n: number, to: number): Check => ({
    text: n + '/' + to + ' ' + text,
    state: n >= to ? 'met' : undefined,
  })
  const risk = (n: number): Check => ({
    text: n + '/' + g.breaches + ' breaches',
    state: n ? 'danger' : undefined,
  })
  switch (id) {
    case 'receipt':
      return {
        title: a < 1 ? 'Breach HQ' : 'Breach Archives',
        checks: [flag('HQ', a > 0), flag('Archives', a > 1)],
      }
    case 'terms':
      return { title: b ? 'R&D breached this round' : 'Breach R&D', checks: [count('rounds', a, g.terms)] }
    case 'license':
      return {
        title: 'End turn untagged',
        checks: [
          count('points', a, g.license),
          flag('HQ', b),
          { text: c === 1 ? '1 tag' : c + ' tags', state: c ? 'danger' : 'met' },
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
        checks: [flag('HQ', a), flag('R&D', b), flag('Archives', c), count('points', d, g.renew)],
      }
    case 'seal':
      return { title: 'Score & guard Archives', checks: [count('points', a, g.seal), risk(b)] }
  }
}

export function Tracker({
  mission,
  turn,
  details,
}: {
  mission: MissionView
  turn: number
  details: () => void
}) {
  const { title, checks } = progress(mission)
  const limit = mission.id === 'seal' ? g.sealTurns : mission.id === 'renew' ? g.renewTurns : undefined
  return (
    <button
      className="objectiveTrack"
      onClick={details}
      aria-haspopup="dialog"
      title={instructions[mission.id]}
    >
      <span className="objectiveHead">
        <span><Glyph name="diamond" /> Objective</span>
        <span className={limit && turn >= limit - 1 ? 'danger' : ''}>
          {turn ? 'Turn ' + turn + (limit ? '/' + limit : '') : 'Setup'}
        </span>
      </span>
      <span className="objectiveBody" aria-live="polite" aria-atomic="true">
        <strong>{title}</strong>
        <span className="checks">
          {checks.map(({ text, checked, state }) => (
            <span key={text + (state ?? '')} className={state}>
              {checked !== undefined && (
                <span role="img" aria-label={checked ? 'Complete' : 'Incomplete'}>
                  <Glyph name={checked ? 'check' : 'outlineDiamond'} />{' '}
                </span>
              )}
              {text}
            </span>
          ))}
        </span>
      </span>
    </button>
  )
}
