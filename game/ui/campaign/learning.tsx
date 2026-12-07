import { useLanguage } from '../i18n/language.tsx'
import { Fragment, useState } from 'react'
import type { Side } from '../../types.ts'
import type { Brief } from '../../protocol.ts'
import { course, courseProgress, pendingLesson, type Exercise } from '../../story/course.ts'
import { Glyph, ScorePips } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { ReadingButton } from '../table/ReadingButton.tsx'
import { LessonText, useLessonNames } from '../table/LessonText.tsx'

// Two possible endings of one position. Trying either is independent
// of starting a match, resuming a lesson or recording course progress.
function AgendaExample() {
  const { t } = useLanguage()
  const names = useLessonNames()
  const [winner, choose] = useState<Side>()
  return <>
    <ReadingButton lesson={{ card: 'offworld_office', part: winner ? 'points' : 'agenda' }} preview />
    <div className="coursePrize">
      <h3>{t('First to 7 points wins')}</h3>
      <p>{t('The {corp} earns points by completing secret projects called agendas. The {runner} earns those points by hacking in and stealing the projects first.')
        .split(/(\{corp\}|\{runner\})/).map((part, i) => part === '{corp}' ? <b key={i} className="corp">{t('Corporation (Corp)')}</b>
          : part === '{runner}' ? <b key={i} className="runner">{t('Runner')}</b> : <LessonText key={i}>{part}</LessonText>)}</p>
    </div>
    <div className="agendaRace">
      <p>{names(t('Only one side gets Offworld Office’s {points}.')).split('{points}').map((part, i) => <Fragment key={i}>
        {i > 0 && <b><Glyph name="points" /> {t('2 points')}</b>}{part}
      </Fragment>)}</p>
      <p role="status">{t(winner === 'corp' ? '5 + 2 = 7. The Corp wins.' :
        winner === 'runner' ? '5 + 2 = 7. The Runner wins.' :
        'Imagine a 5–5 tie. Try either ending.')}</p>
      <div className="agendaEndings" role="group" aria-label={t('Two possible endings')}>
        {(['corp', 'runner'] as const).map(side =>
          <button className={side} key={side} aria-pressed={winner === side}
            onClick={() => choose(winner === side ? undefined : side)}>
            <b>{t(side === 'corp' ? 'Corp scores' : 'Runner steals')}</b>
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
        {e.section && <h3>{t(e.section)}</h3>}
        <button aria-current={active ? 'step' : undefined} aria-description={names(t(e.learns))}
          onClick={() => play(e)}>
          <span className="courseNumber">{i + 1}</span>
          <span className="courseTitle">
            <small><Glyph name={e.side} /> {t(e.side === 'corp' ? 'Corp' : 'Runner')}</small>
            <strong>{t(e.name)}</strong>
          </span>
          <span className="courseState">
            {done && <Glyph name="check" />}
            {(active || pending) && t(state)}
            {!done && <Glyph name="chevron" />}
            {!active && !pending && <span className="srOnly">{done ? t('Complete') + ' · ' : ''}{t(state)}</span>}
          </span>
          {active && <span className="courseGoal">{names(t(e.learns))}</span>}
        </button>
      </li>
    )
  }
  const rows = course.map(row)
  return (
    <Modal label={t('Learn to play')} close={close} wide={!!intro}>
      <small>{t('{done} of {total} lessons complete').replace('{done}', String(complete.size)).replace('{total}', String(course.length))}</small>
      <h2>{t('Learn to play')}</h2>
      {intro ? <>
        <div className="courseIntro">
          <AgendaExample />
          <div className="courseStart">
            <p>{names(t(resume ? intro.learns : intro.side === 'runner' ? 'Start at 0. Steal one agenda, then switch sides to defend it.' :
              'Now play as the Corp. Stop the theft and score Offworld Office yourself.'))}</p>
            <button className={'primary ' + intro.side} onClick={() => play(intro)}>
              {t(resume ? 'Resume lesson {n}' : revisit ? 'Replay lesson {n}' : 'Start lesson {n}').replace('{n}', String(course.indexOf(intro) + 1))}
              {' · '}{t(intro.side === 'corp' ? 'Corp' : 'Runner')}
              <Glyph name="chevron" />
            </button>
            <div className="courseKey"><b>{t('Gold shows your move.')}</b> <b>{t('Blue shows what to read.')}</b></div>
          </div>
        </div>
        {revisit ? <button onClick={() => setRevisit(false)}>{t('Back to lessons')}</button> : <details className="laterLessons">
          <summary>{t('All {n} lessons').replace('{n}', String(course.length))}</summary>
          <ol className="courses">{rows}</ol>
        </details>}
      </> : <>
        <button className="bare" onClick={() => setRevisit(true)}>{t('Revisit the opening example')} <Glyph name="chevron" /></button>
        <p className="courseKey"><b>{t('Gold shows your move.')}</b> <b>{t('Blue shows what to read.')}</b>
          {t('Tap or hover an underlined word for help.')}</p>
        <ol className="courses">{rows}</ol>
        <p>{t('Standard games go to 7 points. The last two lessons use starter decks and go to 6. Play them to the finish, win or lose. You can revisit any lesson.')}</p>
      </>}
    </Modal>
  )
}
