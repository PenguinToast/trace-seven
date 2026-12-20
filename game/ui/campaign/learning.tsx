import { catalogKey } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { cardLabel } from '../cards/names.ts'
import { useState } from 'react'
import type { Side } from '../../types.ts'
import type { Brief } from '../../protocol.ts'
import { course, courseProgress, pendingLesson, type Exercise } from '../../story/course.ts'
import { Glyph, ScorePips } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { keywordText } from '../table/keywordText.tsx'
import { ReadingButton } from '../table/ReadingButton.tsx'
import { LessonContent, LessonText, useLessonNames } from '../table/LessonText.tsx'

// Two possible endings of one position. Trying either is independent
// of starting a match, resuming a lesson or recording course progress.
function AgendaExample() {
  const { t, title, inline } = useLanguage()
  const [winner, choose] = useState<Side>()
  const goal = 'The {corp} scores agendas to earn points. The {runner} can steal them first to claim the points instead.'
  return <>
    <ReadingButton lesson={{ card: 'offworld_office', part: winner ? 'points' : 'agenda' }} preview />
    <div className="coursePrize">
      <h3><LessonText>First to 7 agenda points wins</LessonText></h3>
      <p>{inline(goal, {
        corp: <b key="corp" className="corp">{t('Corporation (Corp)')}</b>,
        runner: <b key="runner" className="runner">{t('Runner')}</b>,
      }).map((part, i) => typeof part === 'string' ? <LessonContent key={i} source={goal}>{part}</LessonContent> : part)}</p>
    </div>
    <div className="agendaRace">
      <p>{inline('Only one side gets {card}’s {points}.', {
        card: cardLabel(title({ id: 'offworld_office' })),
        points: <b key="points"><Glyph name="points" /> {t('2 points')}</b>,
      })}</p>
      <p role="status">{t(winner === 'corp' ? '5 + 2 = 7. The Corp wins.' :
        winner === 'runner' ? '5 + 2 = 7. The Runner wins.' :
        'Imagine a 5–5 tie. Try either ending.')}</p>
      <div className="agendaEndings" role="group" aria-label={t('Two possible endings')}>
        {(['corp', 'runner'] as const).map(side =>
          <button className={side} key={side} aria-pressed={winner === side}
            onClick={() => choose(winner === side ? undefined : side)}>
            <b>{keywordText(side === 'corp' ? 'Corp scores' : 'Runner steals', undefined, true)}</b>
            <span className="track"><ScorePips points={winner === side ? 7 : 5} goal={7} /></span>
          </button>
        )}
      </div>
    </div>
  </>
}

export function Learn({
  games,
  play,
  close,
}: {
  games: Brief[]
  play: (lesson: Exercise) => void
  close: () => void
}) {
  const { t } = useLanguage()
  const names = useLessonNames()
  const complete = courseProgress(games)
  const next = course.find(e => !complete.has(e))
  const [revisit, setRevisit] = useState(false)
  const intro = revisit ? course[0] : next === course[0] || next === course[1] ? next : undefined
  const resume = intro && pendingLesson(games, intro.key)
  const row = (e: Exercise, i: number) => {
    const pending = pendingLesson(games, e.key)
    const done = complete.has(e)
    const active = next === e
    const state = pending ? 'Resume' : done ? 'Play again' : active ? i ? 'Next' : 'Start here' : 'Start'
    return (
      <li key={e.key} className={e.side}>
        {e.section && <h3><LessonText>{e.section}</LessonText></h3>}
        <button aria-current={active ? 'step' : undefined} aria-description={names(t(catalogKey(e.learns)))}
          onClick={() => play(e)}>
          <span className="courseNumber">{i + 1}</span>
          <span className="courseTitle">
            <small><Glyph name={e.side} /> {t(e.side === 'corp' ? 'Corp' : 'Runner')}</small>
            <strong>{keywordText(e.name, undefined, true)}</strong>
          </span>
          <span className="courseState">
            {done && <Glyph name="check" />}
            {(active || pending) && t(state)}
            {!done && <Glyph name="chevron" />}
            {!active && !pending && <span className="srOnly">{done ? t('Complete') + ' · ' : ''}{t(state)}</span>}
          </span>
          {active && <span className="courseGoal">{keywordText(e.learns, undefined, true)}</span>}
        </button>
      </li>
    )
  }
  const rows = course.map(row)
  return (
    <Modal label={t('Learn to play')} close={close} wide={!!intro}>
      <small>{t('{done} of {total} lessons complete', { done: complete.size, total: course.length })}</small>
      <h2>{t('Learn to play')}</h2>
      {intro ? <>
        <div className="courseIntro">
          <AgendaExample />
          <div className="courseStart">
            <p><LessonText>{resume ? intro.learns : intro.side === 'runner' ? 'Start at 0. Steal one agenda, then switch sides to defend it.' :
              'Now play as the Corp. Stop the theft and score Offworld Office yourself.'}</LessonText></p>
            <button className={'primary ' + intro.side} onClick={() => play(intro)}>
              {t(resume ? 'Resume lesson {n}' : revisit ? 'Replay lesson {n}' : 'Start lesson {n}', { n: course.indexOf(intro) + 1 })}
              {' · '}{t(intro.side === 'corp' ? 'Corp' : 'Runner')}
              <Glyph name="chevron" />
            </button>
            <div className="courseKey"><b>{t('Gold shows your move.')}</b> <b>{t('Blue shows what to read.')}</b></div>
          </div>
        </div>
        {revisit ? <button onClick={() => setRevisit(false)}>{t('Back to lessons')}</button> : <details className="laterLessons">
          <summary>{t('All {n} lessons', { n: course.length })}</summary>
          <ol className="courses">{rows}</ol>
        </details>}
      </> : <>
        <button className="bare" onClick={() => setRevisit(true)}>{t('Revisit the opening example')} <Glyph name="chevron" /></button>
        <p className="courseKey"><b>{t('Gold shows your move.')}</b> <b>{t('Blue shows what to read.')}</b>
          {t('Tap or hover an underlined word for help.')}</p>
        <ol className="courses">{rows}</ol>
        <p><LessonText>Standard games go to 7 agenda points. The last two lessons use starter decks and go to 6. Play them to the finish, win or lose. You can revisit any lesson.</LessonText></p>
      </>}
    </Modal>
  )
}
