import { retiredChapter, type Brief } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Modal, Icon } from '../shared.tsx'

type Exercise = { name: string; learns: string; chapter?: number }
const syllabus: Record<Side, Exercise[]> = {
  runner: [
    {
      name: 'Your first run',
      learns: 'Spend clicks and credits, steal an agenda and get past ice.',
      chapter: 1,
    },
    {
      name: 'Build a rig',
      learns: 'Use programs to see deeper into R&D. Play the last turns yourself.',
      chapter: 2,
    },
    {
      name: 'First Runner game',
      learns: 'Challenge a remote and trash an asset. Play to 6 with the smaller starter decks.',
    },
  ],
  corp: [
    {
      name: 'Protect an agenda',
      learns: 'Install ice, defend against a run and advance an agenda to score it.',
      chapter: 4,
    },
    {
      name: 'First Corp game',
      learns: 'Build a new server from scratch. Play to 6 with the smaller starter decks.',
    },
  ],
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
        The Corp hides agendas and scores them. The Runner tries to steal them. Follow the highlights on
        the table to learn either side. These lessons leave your campaign unchanged.
      </p>
      <div className="courses">
        {(['runner', 'corp'] as const).map((s) => (
          <section className={s} key={s}>
            <h3>
              <Icon name={s} /> {s === 'runner' ? 'Runner' : 'Corp'}
            </h3>
            {syllabus[s].map((e, i) => {
              const previous = games.filter(
                (b) => b.side === s && b.chapter === e.chapter && (b.runId === 'lessons' || b.lesson),
              )
              const pending = pendingLesson(previous, s, e.chapter)
              return (
                <button key={i} onClick={() => play(s, e.chapter)}>
                  <strong>
                    {i + 1} · {e.name}
                  </strong>
                  <span>{e.learns}</span>
                  <small>
                    {pending
                      ? 'Resume ↗'
                      : previous.some((g) => g.winner === s)
                      ? '✓ Won · Play again'
                      : 'Start ↗'}
                  </small>
                </button>
              )
            })}
          </section>
        ))}
      </div>
    </Modal>
  )
}
