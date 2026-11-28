import type { Brief } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { course, courseProgress, pendingLesson } from '../../story/course.ts'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { LessonText } from '../table/LessonText.tsx'

export function Learn({
  games,
  play,
  close,
}: {
  games: Brief[]
  play: (s: Side, c?: number) => void
  close: () => void
}) {
  const complete = courseProgress(games)
  const next = course.find(e => !complete.has(e))
  return (
    <Modal close={close}>
      <small>{complete.size} of {course.length} lessons complete</small>
      <h2>Learn to play</h2>
      <p>The Corporation (Corp) earns points by finishing secret projects called <LessonText>agendas</LessonText>.
        The Runner, a hacker, steals them. You’ll switch sides each lesson.</p>
      <p className="courseKey"><b>Gold</b> shows what to select. <b>Blue</b> shows what to watch.
        Hover, focus or tap a dotted underline to learn a term. A solid underline on a card name helps you find it on the board.</p>
      <ol className="courses">
        {course.map((e, i) => {
          const pending = pendingLesson(games, e.side, e.chapter)
          const done = complete.has(e)
          const active = next === e
          const state = pending ? 'Resume' : done ? 'Play again' : active ? i ? 'Next' : 'Start here' : 'Start'
          return (
            <li key={e.key} className={e.side}>
              {e.section && <h3>{e.section}</h3>}
              <button aria-current={active ? 'step' : undefined} aria-description={e.learns}
                onClick={() => play(e.side, e.chapter)}>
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
        })}
      </ol>
      <p>Standard games go to 7 points. The last two lessons use starter decks and go to 6.
        Play them to the finish, win or lose. You can revisit any lesson.</p>
    </Modal>
  )
}
