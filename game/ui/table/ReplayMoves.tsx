import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'
import { localizedLog } from '../i18n/log.ts'
import { parseLog } from './logText.ts'
import { Select } from '../Select.tsx'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import { boardEvents, eventCaption, newEvents, parseTurnHeader } from '../../logEvents.ts'
import type { Tape } from '../../protocol.ts'
import type { Side, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Modal, richText } from '../shared.tsx'
import { capitalize } from './presentation.ts'
import { agendaPoints, isAward } from './agendaFeedback.ts'
import type { ReplayFile } from './replayFile.ts'
import { ReplayDownloads } from './replayExport.tsx'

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
  const award = events.findLast(isAward)
  const event = (award && eventCaption(view, award)) || newEvents(before, view)[0]
  // Don't attribute the next turn's mandatory draw to the previous seat.
  if (event && !parseTurnHeader(event)) return capitalize(event)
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
    const score = before && (['corp', 'runner'] as const).find(s => view[s].points !== before[s].points)
    const change = score ? view[score].points - before[score].points : 0
    return { index, group, actor, label, score, change }
  })
}

export function replayCaption(label: string, language: Language) {
  return language.locale === 'en' ? label : localizedLog(parseLog(label).parts, language).map(p => p.text).join('')
}

export function ReplayMoves({ moves, index, seek, close, file }: {
  moves: ReturnType<typeof replayMoves>
  index: number
  seek: (index: number) => void
  close: () => void
  file: ReplayFile
}) {
  const language = useLanguage()
  const { t } = language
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
  return <Modal label={t("Replay moves")} close={close}>
    <div className="replayMoves">
      <h2>{t('Replay moves')}</h2>
      {moves.length > 1 && <div className="moveFilter">
        <button onClick={() => jump(0)}>{t('Start')}</button>
        <button onClick={() => jump(moves.length - 1)}>{t('End')}</button>
        {groups.length > 1 ? (
          <Select aria-label={t("Show moves by turn")} value={points ? '' : group} onChange={e => {
            pick(e.target.value)
            showPoints(false)
          }}>
            {points && <option value="" disabled>{t('All turns')}</option>}
            {groups.map(g => <option key={g} value={g}>{t(g)}</option>)}
          </Select>
        ) : <span>{t(group)}</span>}
        {moves.some(m => m.score) && (
          <button aria-pressed={points} title={t("Show agenda point changes across all turns")}
            onClick={() => showPoints(!points)}>
            <Glyph name="points" /> {t('Points')}
          </button>
        )}
      </div>}
      <div ref={list} className="moveList">
        {moves.filter(m => points ? m.score : group === m.group).map(m =>
          <button key={m.index} onClick={() => jump(m.index)} aria-current={m.index === index ? 'step' : undefined}>
            <span>{m.index}</span>
            <span>
              {m.actor && <small className={m.actor}>{points && groups.length > 1 && t(m.group) + ' · '}{t(sideName(m.actor))}</small>}
              {richText(replayCaption(m.label, language))}
            </span>
            {m.score && <small className={m.score} aria-label={t(sideName(m.score)) + ' ' + t(agendaPoints(m.change))}>
              {m.change > 0 ? '+' : '−'}{Math.abs(m.change)} <Glyph name="points" />
            </small>}
          </button>)}
      </div>
      <details>
        <summary>{t('Export replay')}</summary>
        <ReplayDownloads {...file} />
      </details>
    </div>
  </Modal>
}
