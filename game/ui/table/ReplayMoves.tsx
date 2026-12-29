import { visibleLimit } from '../disabled.ts'
import { puzzleTurnMessage } from '../../puzzles/messages.ts'
import { damage as damageMessage } from '../../engine/logMessages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { cardName, english, joinMessages, msg, type Message } from '../../engine/messages.ts'
import { moveMessage } from '../../engine/playbackMove.ts'
import type { Language } from '../i18n/translator.ts'
import { Select } from '../Select.tsx'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import { boardEvents, eventMessage, newLogMessages } from '../../logEvents.ts'
import type { Tape } from '../../protocol.ts'
import type { Side, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { puzzleTurn } from '../../puzzles/types.ts'
import { sideName } from '../playerName.ts'
import { Modal, richText } from '../shared.tsx'
import { capitalize } from './presentation.ts'
import { agendaPointMessage, isAward } from './agendaFeedback.ts'
import type { ReplayFile } from './replayFile.ts'
import { ReplayDownloads } from './replayExport.tsx'
import { breakCaptions, type BreakCaption } from './replayBreak.ts'
import { Amount, SplitPrice, TotalPrice } from './BreakPayment.tsx'
import type { References } from './boardReferences.ts'
import { LessonContent } from './LessonText.tsx'

function moveLabel(before: View, view: View, recorded: Message): Message {
  const events = boardEvents(before, view)
  const run = events.find(e => e.kind === 'run' && e.start)
  const started = run && eventMessage(view, run)
  if (started) return started.message
  const label = recorded.key === '@join' && recorded.args?.[1]
  if (label && typeof label === 'object') {
    const prompt = before.phase === 'choice' && before.promptMessage
    const first = label.key === '@join' && label.args?.[0]
    return prompt && JSON.stringify(first) !== JSON.stringify(prompt) ? joinMessages([prompt, label]) : label
  }
  // Only use results visible to the current perspective for private moves.
  const hit = view.flatline
  if (hit?.kind === 'damage') {
    const damage = damageMessage(hit.amount, hit.type)
    return hit.source && cards[hit.source] ? joinMessages([cardName(cards[hit.source]), damage]) : damage
  }
  const award = events.findLast(isAward)
  const event = (award && eventMessage(view, award)) || newLogMessages(before, view)[0]
  if (event && event.turn === undefined) return event.message
  return msg(view.active !== before.active ? 'Turn ended' : 'Private decision')
}

export function replayParts(move: ReturnType<typeof replayMoves>[number], language: Language) {
  const parts = language.parts(move.message)
  if (language.locale === 'en' && parts[0]?.text) parts[0].text = capitalize(parts[0].text)
  return parts
}

export function replayCaption(move: ReturnType<typeof replayMoves>[number], language: Language) {
  return replayParts(move, language).map(part => part.text).join('')
}

export function replayMoves(tape: Tape, solver?: Side) {
  return tape.views.map((_, index) => replayMove(tape, index, solver))
}

export function replayMove(tape: Tape, index: number, solver?: Side) {
  const view = tape.views[index]
  const before = tape.views[index - 1]
  const recorded = tape.decisionMessages?.[index] ?? msg('@legacy', tape.decisions[index])
  const seat = recorded.key === '@join' ? recorded.args?.[0] : recorded
  const fact = tape.moves?.[index]
  const actor: Side | undefined = !before ? undefined : fact && fact.kind !== 'opening' ? fact.actor
    : typeof seat === 'object' && (seat.key === 'corp' || seat.key === 'corp decision') ? 'corp'
    : typeof seat === 'object' && (seat.key === 'runner' || seat.key === 'runner decision') ? 'runner'
    : before.decision
  const broken = breakCaptions(tape).get(index)
  const decision = !actor ? msg(solver ? 'Starting position' : 'Opening deal')
    : fact && fact.kind !== 'private' ? moveMessage(fact, before)
    : !fact && recorded.key === '@legacy' && (tape.perspective === actor || tape.perspective === 'omni') ? recorded
    : moveLabel(before, view, recorded)
  // A later choice still needs its own caption, e.g. which donor paid.
  const continued = broken && fact?.kind !== 'break'
  const message = continued ? joinMessages([decision, broken.message]) : broken?.message ?? decision
  const turn = (before ?? view).turn
  const start = tape.views[0]
  const groupMessage = solver
    ? start.active === solver && tape.views.at(-1)!.turn === start.turn ? msg('Puzzle') : puzzleTurnMessage(puzzleTurn(before ?? view, solver))
    : !turn ? msg('Setup') : msg('Turn {0}', turn)
  const score = before && (['corp', 'runner'] as const).find(s => view[s].points !== before[s].points)
  const change = score ? view[score].points - before[score].points : 0
  return { index, group: english(groupMessage), groupMessage, actor, message, score, change, receipt: continued ? undefined : broken?.receipt }
}

export function ReplayBreak({ receipt, references }: {
  receipt: BreakCaption
  references?: References
}) {
  const { parts, translate } = useLanguage()
  return <span className="replayBreak">
    <span className="replayBreakCards" title={translate(receipt.names)}>
      {references ? <LessonContent references={references}>{parts(receipt.names)}</LessonContent> : translate(receipt.names)}
      {'payment' in receipt && <> · <span className="replayBreakTotal"><TotalPrice payment={receipt.payment} /></span></>}
    </span>
    <span className="replayBreakMath">{'payment' in receipt
      ? <><SplitPrice payment={receipt.payment} /> {receipt.indices}</>
      : <>{translate(receipt.action)}{receipt.counters.map((c, i) => <span key={i}> · <Amount value={c} /></span>)}
        {receipt.flip && <> · {references
          ? <span className="replayFlip" role="img" title={translate(receipt.flip)} aria-label={translate(receipt.flip)}>
            <Glyph name="swap" /><span>{translate(msg('Flip'))}</span> ×1</span>
          : translate(receipt.flip)}</>}
      </>}
    </span>
  </span>
}

export function ReplayMoves({ moves, index, seek, close, file }: {
  moves: ReturnType<typeof replayMoves>
  index: number
  seek: (index: number) => void
  close: () => void
  file: ReplayFile
}) {
  const language = useLanguage()
  const { t, translate } = language
  const groups = useMemo(() => new Map(moves.map(m => [m.group, m.groupMessage])), [moves])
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
        {groups.size > 1 ? (
          <Select aria-label={t("Show moves by turn")} value={points ? '' : group} onChange={e => {
            pick(e.target.value)
            showPoints(false)
          }}>
            {points && <option value="" disabled={visibleLimit(true, 'selection')}>{t('All turns')}</option>}
            {[...groups].map(([key, label]) => <option key={key} value={key}>{translate(label)}</option>)}
          </Select>
        ) : <span>{translate(moves[index].groupMessage)}</span>}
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
              {m.actor && <small className={m.actor}>{points && groups.size > 1 && translate(m.groupMessage) + ' · '}{t(sideName(m.actor))}</small>}
              {m.receipt ? <ReplayBreak receipt={m.receipt} /> : richText(replayCaption(m, language))}
            </span>
            {m.score && <small className={m.score} aria-label={t(sideName(m.score)) + ' ' + translate(agendaPointMessage(m.change))}>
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
