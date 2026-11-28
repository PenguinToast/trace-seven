import { useEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import { boardEvents, eventCaption, newEvents } from '../../logEvents.ts'
import type { Tape } from '../../protocol.ts'
import type { Side, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Modal, richText } from '../shared.tsx'
import { capitalize } from './presentation.ts'
import { downloadReplay, type ReplayFile } from './replayFile.ts'

function moveLabel(before: View, view: View, actor: Side, recorded: string) {
  const events = boardEvents(before, view)
  const run = events.find(e => e.kind === 'run' && e.start)
  if (run) {
    const caption = eventCaption(view, run)
    if (caption) return capitalize(caption)
  }
  if (recorded !== actor + ' decision') {
    const label = recorded.slice((actor + ' · ').length) || 'Decision'
    return before.prompt && before.phase === 'choice' && !label.startsWith(before.prompt)
      ? before.prompt + ' · ' + label : capitalize(label)
  }
  // The seat may see what the move did even when the other player's
  // choice is private. Use only effects visible to this perspective.
  const hit = view.flatline
  if (hit?.kind === 'damage') {
    return [hit.source && cards[hit.source]?.title, hit.amount + ' ' + hit.type + ' damage'].filter(Boolean).join(' · ')
  }
  const award = events.find(e => e.kind === 'score' || e.kind === 'steal')
  const event = (award && eventCaption(view, award)) || newEvents(before, view)[0]
  // Don't attribute the next turn's mandatory draw to the previous seat.
  if (event && !event.startsWith('Turn ')) return capitalize(event)
  return view.active !== before.active ? 'Turn ended' : 'Private decision'
}

export function replayMoves(tape: Tape, puzzle: boolean) {
  return tape.views.map((view, index) => {
    const before = tape.views[index - 1]
    const recorded = tape.decisions[index]
    const actor: Side | undefined = !before ? undefined : recorded.startsWith('corp ') ? 'corp' : 'runner'
    const label = actor ? moveLabel(before, view, actor, recorded) : puzzle ? 'Starting position' : 'Opening deal'
    const turn = (before ?? view).turn
    const group = puzzle ? 'Puzzle' : !turn ? 'Setup' : 'Turn ' + turn
    const score = before && (['corp', 'runner'] as const).find(s => view[s].points > before[s].points)
    const gain = score && view[score].points - before[score].points
    return { index, group, actor, label, score, gain }
  })
}

export function ReplayMoves({ moves, index, seek, close, file: { tape, gzip } }: {
  moves: ReturnType<typeof replayMoves>
  index: number
  seek: (index: number) => void
  close: () => void
  file: ReplayFile
}) {
  const groups = useMemo(() => [...new Set(moves.map(m => m.group))], [moves])
  const [group, pick] = useState(moves[index].group)
  const [points, showPoints] = useState(false)
  const list = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const el = list.current!
    el.scrollTop = 0
    el.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' })
  }, [group, points])
  const jump = (i: number) => { close(); seek(i) }
  return <Modal label="Replay moves" close={close}>
    <div className="replayMoves">
      <h2>Replay moves</h2>
      {moves.length > 1 && <div className="moveFilter">
        <button onClick={() => jump(0)}>Start</button>
        <button onClick={() => jump(moves.length - 1)}>End</button>
        {groups.length > 1 ? (
          <select aria-label="Show moves by turn" value={points ? '' : group} onChange={e => {
            pick(e.target.value)
            showPoints(false)
          }}>
            {points && <option value="" disabled>All turns</option>}
            {groups.map(g => <option key={g}>{g}</option>)}
          </select>
        ) : <span>{group}</span>}
        {moves.some(m => m.score) && (
          <button aria-pressed={points} title="Show agenda points gained across all turns"
            onClick={() => showPoints(!points)}>
            <Glyph name="points" /> Points
          </button>
        )}
      </div>}
      <div ref={list} className="moveList">
        {moves.filter(m => points ? m.score : group === m.group).map(m =>
          <button key={m.index} onClick={() => jump(m.index)} aria-current={m.index === index ? 'step' : undefined}>
            <span>{m.index}</span>
            <span>
              {m.actor && <small className={m.actor}>{points && groups.length > 1 && m.group + ' · '}{sideName(m.actor)}</small>}
              {richText(m.label)}
            </span>
            {m.score && <small className={m.score} aria-label={sideName(m.score) + ' gains ' + m.gain + ' points'}>
              +{m.gain} <Glyph name="points" />
            </small>}
          </button>)}
      </div>
      <details>
        <summary>Export replay</summary>
        <p>{tape.perspective === 'omni' ? 'Includes both players’ private cards, decisions and deck order.'
          : 'Includes the ' + sideName(tape.perspective) + '’s private cards and decisions.'}</p>
        <div className="replayDownloads">
          {gzip && <button onClick={() => downloadReplay(tape, gzip)}>Download .json.gz</button>}
          <button onClick={() => downloadReplay(tape)}>Download JSON</button>
        </div>
      </details>
    </div>
  </Modal>
}
