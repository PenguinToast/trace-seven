import { retiredChapter, type Brief } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Modal, Icon } from '../shared.tsx'

type Exercise = { name: string; learns: string; chapter?: number }
const syllabus: Record<Side, Exercise[]> = {
  runner: [
    {
      name: 'Your first run',
      learns: 'Tour the board. Earn money, steal your first points and get past a defense.',
      chapter: 1,
    },
    {
      name: 'Build your toolkit',
      learns: 'Install programs and break into the Corp’s deck on three different turns.',
      chapter: 2,
    },
    {
      name: 'First Runner game',
      learns: 'Scout a hidden card, then choose your own targets. Play to 6 points.',
    },
  ],
  corp: [
    {
      name: 'Protect an agenda',
      learns: 'Tour the board. Hide a project, stop an attack and score your first points.',
      chapter: 4,
    },
    {
      name: 'First Corp game',
      learns: 'Build your defenses, then decide when it’s safe to score. Play to 6 points.',
    },
  ],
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
      <p>New to the game? Start with <b>Your first run</b>. Follow the gold highlights to play a turn.
        Then try the Corp to see the same board from the other side.</p>
      <div className="courses">
        {(['runner', 'corp'] as const).map((s) => (
          <section className={s} key={s}>
            <h3>
              <Icon name={s} /> {s === 'runner' ? 'Runner · Steal agendas' : 'Corp · Score agendas'}
            </h3>
            {syllabus[s].map((e, i) => {
              const previous = games.filter(
                (b) => b.side === s && b.chapter === e.chapter && (b.runId === 'lessons' || b.lesson) && !retiredChapter(b),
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
