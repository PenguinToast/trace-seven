import type { Brief } from '../../protocol.ts'
import { course, courseProgress, pendingLesson, type Exercise } from '../../story/course.ts'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { LessonText } from '../table/LessonText.tsx'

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
  const introductory = next === course[0] || next === course[1]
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
    <Modal close={close}>
      <small>{complete.size} of {course.length} lessons complete</small>
      <h2>Learn to play</h2>
      {introductory && <p>The Corporation (Corp) earns points by finishing projects called <LessonText>agendas</LessonText>.
        The Runner steals them for points. You’ll play both sides.</p>}
      <p className="courseKey"><b>Gold</b> shows your next move. <b>Blue</b> shows what to watch.
        Tap or hover an underlined word for help.</p>
      {introductory ? <>
        <ol className="courses">{rows.slice(0, 2)}</ol>
        <details className="laterLessons">
          <summary>Explore lessons 3–{course.length}</summary>
          <ol className="courses" start={3}>{rows.slice(2)}</ol>
        </details>
      </> : <>
        <ol className="courses">{rows}</ol>
        <p>Standard games go to 7 points. The last two lessons use starter decks and go to 6.
          Play them to the finish, win or lose. You can revisit any lesson.</p>
      </>}
    </Modal>
  )
}
