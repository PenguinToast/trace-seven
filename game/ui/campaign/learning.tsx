import { retiredChapter, type Brief } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Modal, Icon } from '../shared.tsx'

type Exercise = { name: string; learns: string; chapter?: number }
const syllabus: Record<Side, Exercise[]> = {
  runner: [
    {
      name: 'Your first run',
      learns: 'Earn credits, steal an agenda and break through ice in one turn.',
      chapter: 1,
    },
    {
      name: 'Build your toolkit',
      learns: 'Fit programs into memory. Use them to get into the Corp’s deck.',
      chapter: 2,
    },
    {
      name: 'Cover your tracks',
      learns: 'Steal from HQ. Use a bonus credit during the run and clear your tags before the turn ends.',
      chapter: 3,
    },
    {
      name: 'First Runner game',
      learns: 'Scout a server and weigh the risk of a trap. Then play to 6 points.',
    },
  ],
  corp: [
    {
      name: 'Protect an agenda',
      learns: 'Hide a project behind ice. Stop two runs and score your first points.',
      chapter: 4,
    },
    {
      name: 'First Corp game',
      learns: 'Decide which servers to defend with your money. Then play to 6 points.',
    },
  ],
}

export function introduction(side: Side) {
  return syllabus[side][0]
}

export function exercise(b: Brief) {
  if (b.runId === 'lessons' && !retiredChapter(b))
    return syllabus[b.side].find(e => e.chapter === b.chapter)
}

export function nextLesson(b: Brief) {
  const lane = syllabus[b.side]
  const index = lane.findIndex((e) => e.chapter === b.chapter)
  return lane[index + (b.side === b.winner ? 1 : 0)]
}

export function pendingLesson(games: Brief[], side: Side, chapter?: number) {
  return games.find((b) =>
    b.side === side && b.chapter === chapter && b.runId === 'lessons' && !b.winner && !retiredChapter(b)
  )
}

export function Learn({
  games,
  play,
  close,
}: {
  games: Brief[]
  play: (s: Side, c?: number) => void
  close: () => void
}) {
  return (
    <Modal wide close={close}>
      <h2>Learn to play</h2>
      <p>
        The Corporation (Corp) has secret projects called <b>agendas</b>. Each is a card worth points.
        The Corp gets those points by finishing the project. The Runner, a hacker, gets them by stealing it first.
      </p>
      <p>New to the game? Start with <b>Your first run</b>. Gold shows what to select. Blue shows what to watch.
        Try <b>Protect an agenda</b> to learn how the Corp defends its secrets.</p>
      <div className="courses">
        {(['runner', 'corp'] as const).map((s) => (
          <section className={s} key={s}>
            <h3>
              <Icon name={s} /> {s === 'runner' ? 'Runner · Steal agendas' : 'Corp · Score agendas'}
            </h3>
            {syllabus[s].map((e, i) => {
              const previous = games.filter(
                (b) => b.side === s && b.chapter === e.chapter && b.runId === 'lessons' && !retiredChapter(b),
              )
              const pending = pendingLesson(previous, s, e.chapter)
              const first = s === 'runner' && i === 0 && !previous.length
              return (
                <button key={i} data-first={first || undefined} onClick={() => play(s, e.chapter)}>
                  <strong>
                    {i + 1} · {e.name}
                  </strong>
                  <span>{e.learns}</span>
                  <small>
                    {pending
                      ? 'Resume ↗'
                      : previous.some((g) => g.winner === s)
                      ? '✓ Won · Play again'
                      : first ? 'Start here ↗' : 'Start ↗'}
                  </small>
                </button>
              )
            })}
          </section>
        ))}
      </div>
      <p>Standard games go to 7 agenda points. Each side finishes with a shorter game to 6 using
        starter decks. Lessons save separately from the campaign.</p>
    </Modal>
  )
}
