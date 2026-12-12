import { useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import { moveMessage } from '../../engine/playbackMove.ts'
import { stops } from '../../engine/timing.ts'
import { recordReply, type OpponentStep, type ReplyOffer } from '../../puzzles/author.ts'
import { matchesBoard } from '../../puzzles/conditions.ts'
import { siteTitle } from '../../puzzles/editorZones.ts'
import type { PublishedPuzzle, PuzzleDecision, PuzzleMoment } from '../../puzzles/types.ts'
import { stableJSON } from '../../stableJSON.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'
import { useCardArt } from '../cards/artwork.ts'
import { Icon, richText } from '../shared.tsx'
import { ConditionEditor, conditionSummary } from './ConditionEditor.tsx'
import type { useRecorder } from './useRecorder.ts'
import './replies.css'

type Recorder = ReturnType<typeof useRecorder>

function replyName(rec: Recorder, line: number, index: number, lang: Language) {
  const { decisions, replies } = rec.lines[line]
  const move = (decisions ?? replies)?.[index]?.move
  if (!move) return lang.t('Architect')
  const step = rec.reviews[line]?.steps?.find(s => s.rule === index)
  return lang.translate(step?.caption ?? moveMessage(move))
}

function context(at: PuzzleMoment, lang: Language, includeTurn = true) {
  const { t } = lang
  const name = at.ice || at.focus
  const card = name && cards[name] && lang.card(cards[name]).title
  return [includeTurn && t('Turn') + ' ' + at.turn,
    at.clicks !== undefined ? t('Clicks') + ' ' + at.clicks : at.window && t(stops[at.window]),
    at.server && siteTitle(at.server, t).replace(/ (\d+)$/, '\u00a0$1'),
    [card, at.position && '#' + at.position].filter(Boolean).join('\u00a0'),
    at.occurrence > 1 && '×' + at.occurrence,
  ].filter(Boolean).join(' · ')
}

function removeRule(rec: Recorder, i: number) {
  const lines = rec.lines.slice()
  const line = lines[rec.index]
  const decisions = line.decisions?.filter((_, j) => i !== j)
  const replies = line.replies?.filter((_, j) => i !== j)
  lines[rec.index] = decisions ? { moves: line.moves, decisions }
    : replies?.length ? { ...line, replies } : { moves: line.moves }
  return lines
}

export type ReplyForm = { picked?: string; when?: PuzzleDecision['when']; repeat?: boolean; bundled?: boolean }

function ReplyChoices({ options, architect, picked, choose }: {
  options: ReplyOffer['options']; architect: boolean; picked?: string; choose: (key: string) => void
}) {
  const { t, translate } = useLanguage()
  const [expanded, expand] = useState(false)
  const [query, search] = useState('')
  const toggle = useRef<HTMLButtonElement>(null)
  const choices = options.map(o => ({ key: o.key, text: translate(o.caption) }))
  if (architect) choices.push({ key: '', text: t('Architect') })
  const long = options.length > 6
  const filter = long && expanded ? query.trim().toLocaleLowerCase() : ''
  const shown = filter ? choices.filter(o => o.text.toLocaleLowerCase().includes(filter)) : choices
  return <div className="pbReplyPick" role="group" aria-label={t('Opponent replies')}>
    {long && <button className="pbChooseMove" ref={toggle} aria-expanded={expanded} value={picked}
      onClick={() => { expand(!expanded); search('') }}>
      <span>{richText(choices.find(o => o.key === picked)?.text ?? t('Choose'))}</span>
      <span>{t(expanded ? 'Close' : 'More actions')}<Icon name="chevron" /></span>
    </button>}
    {long && expanded && options.length > 10 && <input type="search" aria-label={t('Search')} placeholder={t('Search')}
      value={query} onChange={e => search(e.target.value)} />}
    {(!long || expanded) && <div className="pbChoices">
      {shown.map(({ key, text }) =>
        <button key={key} value={key} aria-pressed={picked === key}
          onClick={() => { choose(key); expand(false); toggle.current?.focus() }}>
          <span className="pbChoiceMark">{picked === key && <Icon name="check" />}</span>
          <span>{richText(text)}</span>
        </button>)}
      {!shown.length && <button onClick={() => search('')}>{t('No matches · Clear filter')}</button>}
    </div>}
  </div>
}

export function Replies({ rec, draft, form, set, close }: {
  rec: Recorder; draft: PublishedPuzzle; form: ReplyForm; set: (form: ReplyForm) => void; close: () => void
}) {
  const lang = useLanguage(), { t, translate } = lang
  const art = useCardArt()
  const { board, lines, index, play, busy, cursor, capture, setCapture } = rec
  const { step, options, selected, board: full } = board!.offer!
  const { at, rule } = step
  const line = lines[index]
  const legacy = !!line.replies?.length || lines.length > 1 && !draft.decisions
  const existing = rule === undefined ? undefined : line.decisions?.[rule]
  const delegated = existing && !existing.move
  const initial = delegated ? '' : options.some(o => o.key === selected) ? selected : legacy ? options[0]?.key : ''
  const picked = form.picked ?? initial
  const when = 'when' in form ? form.when : existing?.when ?? (rule === 0 ? line.preferWhen : undefined)
  const repeat = form.repeat ?? !!existing?.repeat
  const choice = options.find(o => o.key === picked)
  const first = lines.find(l => l.replies?.length)?.replies?.[0]
  const opening = !first || first.turn === at.turn && first.clicks === at.clicks
  const canEdit = !legacy || (!!at.clicks && at.turn < (draft.turns ?? 1) && (opening || rule !== undefined || board?.steps?.some(s => s.rule !== undefined)))
  const canCondition = !legacy || (rule === 0 && lines.length > 1)
  const conflict = !legacy && when && !matchesBoard(full, when)
  const hasRest = cursor < line.moves.length || rule !== undefined || !!rec.review?.view.winner
  const changed = picked !== initial && (!!choice || !!existing?.move)
  const other = lines.flatMap((l,i) => {
    const n = l.decisions?.findIndex(d => stableJSON(d.at) === stableJSON(at)) ?? -1
    return i !== index && n >= 0 ? [{ i, n, d: l.decisions![n] }] : []
  })
  const fork = hasRest && changed && lines.length < 8
  const inserting = rule === undefined || board?.steps?.some(s => s.rule === rule)
  const max = inserting && (line.decisions ?? line.replies ?? []).length >= 24
  const side = t(draft.side === 'runner' ? 'Corp' : 'Runner')
  const detail = context(at, lang, false)
  const target = at.ice || at.focus
  const stop = (board!.steps?.length ?? 0) + 1
  const commit = (branching: boolean) => {
    const decision: PuzzleDecision = { at, ...(choice && {move: choice.move}), ...(when && {when}), ...(repeat && {repeat: true}) }
    const change = recordReply(draft, index, board!, decision, branching)
    close()
    void play(conflict ? 0 : cursor, undefined, { ...change, capture: !conflict && capture, stop: !conflict && capture ? stop : undefined })
  }
  function skip(finish: boolean) {
    close()
    if (finish) setCapture(false)
    void play(cursor, undefined, finish ? {} : { capture: true, stop })
  }
  return <div className="pbReply">
    <div className={'pbMoment ' + (draft.side === 'runner' ? 'corp' : 'runner')}>
      {target && cards[target] && <img alt="" src={art(cards[target].art)} />}
      <div><small>{side} · {t('Turn')} {at.turn}{lines.length > 1 && ' · ' + t('Line {n}', { n: index + 1 })}</small>
        {detail && <strong>{detail}</strong>}
        <span>{t(rule === undefined || existing && !existing.move ? 'Architect' : 'Recorded')} · {richText(translate(step.caption))}</span>
      </div>
      <button onClick={close} aria-label={t('View board')} title={t('View board')}><Icon name="watch" /><span>{t('View board')}</span></button>
    </div>
    {canEdit ? <>
      <ReplyChoices options={options} picked={picked}
        architect={!legacy && (hasRest || lines.length > 1 || !!when || repeat || !picked)}
        choose={picked => set({ ...form, picked, bundled: false })} />
      {form.bundled && <p role="alert" className="pbWarn">{t('Choose one action at a time from the reply list.')}</p>}
      {at.window === 'approach-ice' && at.copy && <label className="pbRepeat">
        <input type="checkbox" checked={repeat} onChange={e => set({ ...form, repeat: e.currentTarget.checked })} />
        {t('On later approaches too')}
      </label>}
      {canCondition && <div>
        {when && <span className="pbCap">{t(legacy ? 'Prefer when' : 'Only when')}</span>}
        <ConditionEditor puzzle={draft} board={full} condition={when} onChange={when => set({ ...form, when })} />
      </div>}
      {other.length > 0 && <div className="pbOthers">
        <span className="pbCap">{t('Other replies here')}</span>
        {other.map(({ i, n, d }) => <p key={i}><b>{t('Line {n}', { n: i + 1 })}</b> · {d.when ? conditionSummary(d.when, lang) :
          t('Otherwise')} · {replyName(rec, i, n, lang)}</p>)}
      </div>}
      {max || changed && lines.length === 8 ? <p>{t('Up to 8 lines and 24 replies per line.')}</p>
        : conflict ? <p className="pbWarn">{t('This opening misses the condition. Replay from an earlier move.')}</p>
        : hasRest && !changed ? <p>{t('Choose a different reply to branch here.')}</p>
        : fork && <p>{t('Keep this line and record another reply from here.')}</p>}
      {when && !legacy && <p>{t('When no reply applies, Architect decides.')}</p>}
      <div className="pbFlow">
        {fork && <button className="pbPrimary" disabled={busy || max} onClick={() => commit(true)}>
          <Icon name="plus" />{t('Branch here')}</button>}
        <button className={fork ? '' : 'pbPrimary'} disabled={busy || max || ((legacy || !!picked) && !choice)}
          onClick={() => commit(false)}>{t(conflict ? 'Apply and replay' : hasRest ? 'Update this line' : 'Record reply')}</button>
        {rule !== undefined && <button disabled={busy} onClick={() => {
          close()
          void play(cursor, undefined, { lines: removeRule(rec, rule) })
        }}>{t('Remove reply')}</button>}
      </div>
    </> : <p>{t('These imported plans control actions between turns.')}</p>}
    {rule === undefined && <div className="pbFlow pbDelegate">
      {capture && <button disabled={busy} onClick={() => skip(false)}>{t('Let Architect choose')}</button>}
      <button disabled={busy} onClick={() => skip(true)}>{t('Let Architect finish')}</button>
    </div>}
  </div>
}


function timeline(rec: Recorder, lang: Language) {
  const { mode, board, review } = rec
  const current = mode === 'record'
  const steps = current && (board?.steps?.length ?? 0) > (review?.steps?.length ?? 0) ? board!.steps! : review?.steps ?? []
  const line = rec.lines[rec.index]
  const captions = [lang.t('Starting position'), ...line.moves.map(m => lang.translate(moveMessage(m)))]
  return { current, steps, line, captions }
}

export function NewLine({ rec, close, cancel }: { rec: Recorder; close: () => void; cancel: () => void }) {
  const lang = useLanguage(), { t } = lang
  const { lines, index, review, cursor, busy, play } = rec
  const { current, steps, line, captions } = timeline(rec, lang)
  const last = Math.max(0, (review?.validCount ?? 0) - Number(!!review?.view.winner))
  const [from, setFrom] = useState(current && cursor <= last ? cursor : 0)
  function addLine(after: number) {
    const used = Math.max(-1, ...steps.filter(s => s.after <= after).map(s => s.rule ?? -1))
    const kept = lines.map(l => ({ moves: l.moves, decisions: l.decisions ?? [] }))
    kept.push({ moves: line.moves.slice(0, after), decisions: kept[index].decisions.slice(0, used + 1) })
    close()
    rec.setCapture(true)
    void play(after, undefined, { lines: kept, index: kept.length - 1 })
  }
  return <div className="pbSolution">
    <p>{t('Keep the earlier moves and record a different opponent reply.')}</p>
    <span className="pbCap">{t('Continue after')}</span>
    <ol className="pbFrom" aria-label={t('Continue after')}>
      {captions.slice(0, last + 1).map((caption, i) => <li key={i}>
        <button value={i} aria-pressed={from === i} onClick={() => setFrom(i)}
          ref={node => { if (node && from === i) node.scrollIntoView({ block: 'nearest' }) }}>
          <b>{i || '–'}</b><span>{richText(caption)}</span>{from === i && <Icon name="check" />}
        </button>
      </li>)}
    </ol>
    <div className="pbFlow">
      <button disabled={busy} className="pbPrimary" onClick={() => addLine(from)}>{t('Record solution')}</button>
      <button onClick={cancel}>{t('Cancel')}</button>
    </div>
  </div>
}

export function Recording({ rec, seek, inspect, add }: {
  rec: Recorder; seek: (step: number) => void; inspect: (step: OpponentStep, stop: number) => void; add: () => void
}) {
  const lang = useLanguage(), { t, translate } = lang
  const { lines, index, board, review, reviews, cursor, busy, play } = rec
  const { current, steps, line, captions } = timeline(rec, lang)
  const [confirm, setConfirm] = useState(false)
  const canAdd = lines.length < 8 && (line.decisions || lines.length === 1 && !line.replies?.length)
  const rules = line.decisions ?? line.replies ?? []
  const status = (i: number) => reviews[i]?.verified ? t('Solution verified')
    : reviews[i]?.error ? t('Needs edits') : t('In progress')
  const opponent = (step: OpponentStep,j: number) => {
    const n = step.rule
    const d = n !== undefined && line.decisions?.[n]
    const when = d ? d.when : n === 0 && line.preferWhen
    return <li key={'opp' + j} className="pbOpp"><button disabled={busy}
      aria-current={current && board?.offer && j === board.steps?.length ? 'step' : undefined}
      onClick={() => inspect(step, j)}>
      <Icon name="swap" /><span>
        <small>{t(n === undefined || d && !d.move ? 'Architect' : 'Recorded')} · {context(step.at, lang)}</small>
        {richText(translate(step.caption))}
        {when && <small className={step.mismatch ? 'pbWarn' : ''}>{conditionSummary(when,lang)}</small>}
      </span><Icon name="edit" /></button></li>
  }
  return <>
    {lines.length > 1 && <>
      <div className="pbLines" role="group" aria-label={t('Solution')}>
        {lines.map((l, i) => {
          const rules = l.decisions ?? l.replies
          const diff = rules?.findIndex((rule, j) =>
            lines.some(other => stableJSON((other.decisions ?? other.replies)?.[j]) !== stableJSON(rule))) ?? -1
          const name = t('Line {n}', { n: i + 1 })
          const reply = rules?.length ? replyName(rec, i, Math.max(diff, 0), lang) : t('Architect')
          return <button key={i} value={i} aria-pressed={i === index} disabled={busy}
            aria-label={[name, status(i), reply].join(' · ')} onClick={() => {
              setConfirm(false)
              if (i !== index) void play(reviews[i]?.validCount ?? l.moves.length, undefined, { index: i })
            }}>
            <strong>{name}
              <span className={reviews[i]?.verified ? 'pbOk' : reviews[i]?.error ? 'pbWarn' : ''} title={status(i)}>
                <Icon name={reviews[i]?.verified ? 'check' : reviews[i]?.error ? 'interrupt' : 'edit'} />
              </span>
            </strong>
            <span>{richText(reply)}</span>
          </button>
        })}
      </div>
      {confirm && <div className="pbFlow">
        <button disabled={busy} className="pbWarn" onClick={() => {
          const next = lines.filter((_, n) => n !== index)
          if (next.length === 1 && next[0].preferWhen) next[0] = { ...next[0], preferWhen: undefined }
          setConfirm(false)
          void play(next[0].moves.length, undefined, {index:0, lines:next})
        }}>{t('Remove line')} · {index + 1}</button>
        <button onClick={() => setConfirm(false)}>{t('Cancel')}</button>
      </div>}
      <p>{t('Each line needs a verified win.')} {t('Matching conditions come first. Ties rotate on restart.')}</p>
    </>}
    {!confirm && (canAdd && !!line.moves.length || lines.length > 1) && <div className="pbFlow pbManage">
      {canAdd && !!line.moves.length && <button disabled={busy} onClick={add}><Icon name="plus" />{t('New line')}</button>}
      {lines.length > 1 && <button disabled={busy} aria-label={t('Remove line')} title={t('Remove line')}
        onClick={() => setConfirm(true)}><Icon name="delete" />{t('Line {n}', { n: index + 1 })}</button>}
    </div>}
    {line.moves.length > 0 && <>
      <p>{steps.length ? t('Select an opponent move to change it or branch here.') + ' ' + t('Make a different move to replace the rest of this line.') :
        t('Choose a move to continue from there. A different move replaces the rest of the recording.')}</p>
      <ol>{captions.flatMap((caption, i) => [
        <li key={i}><button disabled={busy || i > (review?.validCount ?? 0)}
          aria-current={current && i === cursor && !board?.offer ? 'step' : undefined} onClick={() => seek(i)}>
          <b>{i || '–'}</b><span>{richText(caption)}</span>
          <Icon name={i === line.moves.length && review?.verified ? 'check' : i > (review?.validCount ?? 0) ? 'interrupt' : 'chevron'} />
        </button></li>,
        ...steps.flatMap((step,j) => step.after === i ? [opponent(step,j)] : []),
        ...(current && board?.offer && i === cursor && !steps[board.steps?.length ?? 0] ?
          [opponent(board.offer.step, board.steps?.length ?? 0)] : []),
      ])}</ol>
    </>}
    {rules.map((rule,i) => !steps.some(step => step.rule === i) && <div className="pbOrphan" key={i}>
      <span>{'at' in rule && context(rule.at, lang)} · {rule.move ? translate(moveMessage(rule.move)) : t('Architect')}</span>
      <small>{t('No matching decision')}</small>
      <button disabled={busy} onClick={() => play(0, undefined, {lines:removeRule(rec,i)})}>{t('Remove reply')}</button>
    </div>)}
  </>
}
