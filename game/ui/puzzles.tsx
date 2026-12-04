import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useCardArt } from './cards/artwork.ts'
import { winCondition } from '../outcomes.ts'
import { useMemo, useState } from 'react'
import { cards } from '../catalog.ts'
import type { Brief, Snapshot } from '../protocol.ts'
import { puzzles } from '../puzzles/index.ts'
import type { Puzzle } from '../puzzles/types.ts'
import { cardMentions } from './cards/cardMentions.tsx'
import { puzzleDecks } from '../puzzles/setup.ts'
import { Glyph, Icon } from './icons.tsx'
import { Details, Modal, two } from './shared.tsx'
import './puzzles.css'

const levels = ['Introductory', 'Intermediate', 'Advanced', 'Expert']
const sides = ['runner', 'corp'] as const
const solved = (games: Brief[]) => new Set(games.filter((g) => g.solved).map((g) => g.puzzle))

export function nextPuzzle(current: string, games: Brief[]) {
  const done = solved(games)
  const i = puzzles.findIndex((p) => p.id === current)
  const remaining = [...puzzles.slice(i + 1), ...puzzles.slice(0, i)].filter(p => !done.has(p.id))
  return remaining.find(p => (p.difficulty === 4) === (puzzles[i].difficulty === 4)) ?? remaining[0]
}

export function PuzzleLibrary({ games, play, offline, expert, setExpert }: {
  games: Brief[]
  expert: boolean
  setExpert: (value: boolean) => void
  play: (p: Puzzle) => void
  offline: boolean
}) {
  const cardArt = useCardArt()
  const done = solved(games)
  const [selected, select] = useState(games.find((g) => g.puzzle)?.side ?? 'runner')
  const groups = sides.map((side) => {
    const series = puzzles.filter(p => p.side === side)
    const entries = expert ? series.filter(p => p.difficulty === 4) : series
    const count = entries.filter(p => done.has(p.id)).length
    return { side, series, entries, progress: count + ' / ' + entries.length + ' solved' }
  })
  return (
    <main className="puzzleLibrary">
      <header>
        <div className="puzzleFilter">
          <h1>Puzzles</h1>
          <ChoiceGroup value={expert} role="group" aria-label="Puzzle difficulty">
            <button aria-pressed={!expert} onClick={() => setExpert(false)}>All</button>
            <button aria-pressed={expert} onClick={() => setExpert(true)}>Expert</button>
          </ChoiceGroup>
        </div>
        <p>Meet the goal in one turn. Step back to try a different move.
          {games.some(g => g.puzzle && g.guestExpiresAt) && ' Guest attempts and solves expire 30 days after the last move.'}
        </p>
      </header>
      <ChoiceGroup value={selected} className="segments puzzleSwitch" role="group" aria-label="Puzzle side">
        {groups.map(({ side, progress }) => (
          <button key={side} className={side} aria-pressed={side === selected} onClick={() => select(side)}>
            <Icon name={side} /><span>{side}<span>{progress}</span></span>
          </button>
        ))}
      </ChoiceGroup>
      <div className="puzzleSides" key={expert ? 'expert' : 'all'} data-side={selected}>
        {groups.map(({ side, series, entries, progress }) => {
          return (
            <section className={side} key={side} aria-label={side + ' puzzles'}>
              <header>
                <h2><Icon name={side} /> {side === 'runner' ? 'Runner' : 'Corp'}</h2>
                <span>{progress}</span>
              </header>
              {entries.map((p) => {
                const attempt = games.find(g => g.puzzle === p.id)
                const status = done.has(p.id) ? <><Glyph name="check" /> Solved</> : !attempt ? '' : attempt.winner ? 'Attempted' : 'Resume'
                return (
                  <button className="puzzleEntry" key={p.id} onClick={() => play(p)} disabled={offline}>
                    <span className="puzzleArt" style={{ backgroundImage: 'url(' + cardArt(cards[p.art].art) + ')' }} />
                    <span className="puzzleCopy">
                      <span className="puzzleMeta">
                        {two(series.indexOf(p) + 1)} <span aria-hidden="true">·</span> {levels[p.difficulty - 1]}
                        {status && <b>{status}</b>}
                      </span>
                      <strong>{p.title}</strong>
                      <span>{p.goal}</span>
                    </span>
                    <Icon name="arrow" />
                  </button>
                )
              })}
            </section>
          )
        })}
      </div>
    </main>
  )
}

export type PuzzleControls = {
  position: Puzzle
  next?: () => void
  library: () => void
  review: () => void
}

export function PuzzleDesk({ puzzle, snap, disabled, press, log }: {
  puzzle: PuzzleControls
  snap: Snapshot
  disabled: boolean
  log: () => void
  press: (key: string) => void
}) {
  const { position: p, library, next, review } = puzzle
  const { brief: b, view } = snap
  const [open, setOpen] = useState(false)
  const [revealed, reveal] = useState(0)
  const [info, inspect] = useState('')
  const mention = useMemo(() => {
    const { corp, runner } = puzzleDecks(p)
    return cardMentions(Object.keys({ ...corp.cards, ...runner.cards }), inspect)
  }, [p])
  const won = b.winner === b.side
  const steps = typeof p.solution === 'string' ? [p.solution] : p.solution
  const shown = won ? steps.length : Math.max(0, revealed - p.hints.length)
  const condition = winCondition(view)
  const fail = condition === 'turnEnded' ? 'Turn ended'
    : condition === 'flatline' ? 'Flatlined' : 'Goal missed'
  const restart = () => {
    reveal(0)
    press('reset-puzzle')
  }
  return (
    <section className={'puzzleDesk' + (b.winner ? ' finished' : '')} aria-label="Puzzle goal">
      <div className="puzzleScope"><Icon name="puzzles" /> {b.winner ? p.title : 'This turn'}</div>
      {b.winner && (
        <div className="puzzleResult">
          <h2 role="status">{won ? 'Puzzle solved' : fail}</h2>
          <button className="bare compactLog" aria-label="Match log" title="Match log" aria-haspopup="dialog" onClick={log}>
            <Icon name="log" />
          </button>
        </div>
      )}
      <strong>{mention(p.goal)}</strong>
      {won ? <p>{mention(p.insight)}</p> : !b.winner && (
        <p className="puzzleIntel"><small>Starting position</small>{mention(p.intel)}</p>
      )}
      <div className="puzzleActions">
        <button aria-haspopup="dialog" onClick={() => setOpen(true)}>
          {won ? 'Solution' : <><span className="compactIntel">Intel &amp; </span>Hints</>}
        </button>
        <button disabled={disabled || !snap.undo} onClick={() => press('undo')}>Step back</button>
        <button disabled={disabled || !snap.undo} onClick={restart} className={b.winner && !won ? 'primary' : ''}>Restart</button>
      </div>
      {b.winner && (
        <div className="puzzleAfter">
          {won && next && <button className="primary" disabled={disabled} onClick={next}>Next puzzle <Icon name="arrow" /></button>}
          <button disabled={disabled} onClick={review}>Review moves</button>
          <button onClick={library}>{won && !next ? 'All puzzles solved' : 'All puzzles'}</button>
        </div>
      )}
      {info && (
        <Modal close={() => inspect('')} wide label={cards[info].title}>
          <Details card={cards[info]} />
        </Modal>
      )}
      {open && (
        <Modal label={p.title} close={() => setOpen(false)}>
          <div className={'puzzleNotes ' + p.side}>
            <small>{p.side} · {levels[p.difficulty - 1]}</small>
            <h2>{p.title}</h2>
            <strong>{mention(p.goal)}</strong>
            <p><small>Starting position</small>{mention(p.intel)}</p>
            <div aria-live="polite">
              {shown > 0 ? (
                <section>
                  <small>One solution</small>
                  {steps.length === 1 ? <p>{mention(steps[0])}</p> :
                    <ol>{steps.slice(0, shown).map((step, i) => <li key={i}>{mention(step)}</li>)}</ol>}
                </section>
              ) : p.hints.slice(0, revealed).map((h, i) => (
                <section key={i}><small>Hint {i + 1}</small><p>{mention(h)}</p></section>
              ))}
            </div>
            {shown < steps.length && (
              <div className="puzzleActions">
                {revealed < p.hints.length ? <button onClick={() => reveal(revealed + 1)}>Show hint {revealed + 1}</button>
                  : steps.length > 1 && <button onClick={() => reveal(revealed + 1)}>
                    Show step {shown + 1} of {steps.length}
                  </button>}
                {(!shown || shown + 1 < steps.length) &&
                  <button onClick={() => reveal(p.hints.length + steps.length)}>Reveal solution</button>}
              </div>
            )}
            <button onClick={() => setOpen(false)}>Back to board</button>
          </div>
        </Modal>
      )}
    </section>
  )
}
