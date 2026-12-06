import { useState } from 'react'
import type { Side } from '../../types.ts'
import type { Brief } from '../../protocol.ts'
import { course, courseProgress, pendingLesson, type Exercise } from '../../story/course.ts'
import { Glyph, ScorePips } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { ReadingButton } from '../table/ReadingButton.tsx'
import { LessonText } from '../table/LessonText.tsx'

// Two possible endings of one position. Trying either is independent
// of starting a match, resuming a lesson or recording course progress.
function AgendaExample() {
  const [winner, choose] = useState<Side>()
  return <>
    <ReadingButton lesson={{ card: 'offworld_office', part: winner ? 'points' : 'agenda' }} preview />
    <div className="coursePrize">
      <h3>First to 7 points wins</h3>
      <p>The <b className="corp">Corporation (Corp)</b> earns points by completing secret projects called <LessonText>agendas</LessonText>.
        The <b className="runner">Runner</b> earns those points by hacking in and stealing the projects first.</p>
    </div>
    <div className="agendaRace">
      <p>Only one side gets Offworld Office’s <b><Glyph name="points" /> 2 points</b>.</p>
      <p role="status">{winner === 'corp' ? '5 + 2 = 7. The Corp wins.' :
        winner === 'runner' ? '5 + 2 = 7. The Runner wins.' :
        'Imagine a 5–5 tie. Try either ending.'}</p>
      <div className="agendaEndings" role="group" aria-label="Two possible endings">
        {(['corp', 'runner'] as const).map(side =>
          <button className={side} key={side} aria-pressed={winner === side}
            onClick={() => choose(winner === side ? undefined : side)}>
            <b>{side === 'corp' ? 'Corp scores' : 'Runner steals'}</b>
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
        {e.section && <h3>{e.section}</h3>}
        <button aria-current={active ? 'step' : undefined} aria-description={e.learns}
          onClick={() => play(e)}>
          <span className="courseNumber">{i + 1}</span>
          <span className="courseTitle">
            <small><Glyph name={e.side} /> {e.side}</small>
            <strong>{e.name}</strong>
          </span>
          <span className="courseState">
            {done && <Glyph name="check" />}
            {(active || pending) && state}
            {!done && <Glyph name="chevron" />}
            {!active && !pending && <span className="srOnly">{done ? 'Complete · ' : ''}{state}</span>}
          </span>
          {active && <span className="courseGoal">{e.learns}</span>}
        </button>
      </li>
    )
  }
  const rows = course.map(row)
  return (
    <Modal label="Learn to play" close={close} wide={!!intro}>
      <h2>Learn to play</h2>
      <small>{complete.size} of {course.length} lessons complete</small>
      {intro ? <>
        <div className="courseIntro">
          <AgendaExample />
          <div className="courseStart">
            <p>{resume ? intro.learns : intro.side === 'runner' ? 'Start at 0. Steal one agenda, then switch sides to defend it.' :
              'Now play as the Corp. Stop the theft and score Offworld Office yourself.'}</p>
            <button className={'primary ' + intro.side} onClick={() => play(intro)}>
              {resume ? 'Resume' : revisit ? 'Replay' : 'Start'} lesson {course.indexOf(intro) + 1} · {intro.side}
              <Glyph name="chevron" />
            </button>
            <div className="courseKey"><b>Gold</b> shows your move. <b>Blue</b> shows what to read.</div>
          </div>
        </div>
        {revisit ? <button onClick={() => setRevisit(false)}>Back to lessons</button> : <details className="laterLessons">
          <summary>All {course.length} lessons</summary>
          <ol className="courses">{rows}</ol>
        </details>}
      </> : <>
        <button className="bare" onClick={() => setRevisit(true)}>Revisit the opening example <Glyph name="chevron" /></button>
        <p className="courseKey"><b>Gold</b> shows your move. <b>Blue</b> shows what to read.
          Tap or hover an underlined word for help.</p>
        <ol className="courses">{rows}</ol>
        <p>Standard games go to 7 points. The last two lessons use starter decks and go to 6.
          Play them to the finish, win or lose. You can revisit any lesson.</p>
      </>}
    </Modal>
  )
}
