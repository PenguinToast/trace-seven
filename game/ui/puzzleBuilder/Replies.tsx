import { cardLabel } from '../cards/names.ts'
import { pending, visibleLimit } from '../disabled.ts'
import { puzzleTurnMessage } from '../../puzzles/messages.ts'
import { useEffect, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import { moveMessage } from '../../engine/playbackMove.ts'
import { stops } from '../../engine/timing.ts'
import { actionRepliesOnly, momentKey, recordReply, type ConditionEvaluation, type ReplyOffer } from '../../puzzles/author.ts'
import { errorMessage } from '../../engine/messageError.ts'
import { siteTitle } from '../../puzzles/editorZones.ts'
import type { PublishedPuzzle, PuzzleDecision, PuzzleMoment } from '../../puzzles/types.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'
import { useCardArt } from '../cards/artwork.ts'
import { Icon, richText } from '../shared.tsx'
import { ConditionEditor, conditionSummary } from './ConditionEditor.tsx'
import type { useRecorder } from './useRecorder.ts'
import './replies.css'

export type Recorder = ReturnType<typeof useRecorder>

// Reuse a result only for the exact replay and condition that requested
// it. Rapid edits coalesce, and a late answer cannot choose a cursor.
function useEvaluation({ board, previewCondition }: Recorder, when: PuzzleDecision['when']) {
  const [result, set] = useState<{
    board: Recorder['board']; when: PuzzleDecision['when']
    evaluation?: ConditionEvaluation; error?: ReturnType<typeof errorMessage>
  }>()
  useEffect(() => {
    if (!when) return
    let active = true
    const timer = setTimeout(() => {
      previewCondition(when).then(
        evaluation => { if (active) set({ board, when, evaluation }) },
        e => { if (active) set({ board, when, error: errorMessage(e) }) }
      )
    }, 180)
    return () => { active = false; clearTimeout(timer) }
  }, [board, when])
  return result && result.board === board && result.when === when ? result : undefined
}

function replyName(rec: Recorder, line: number, index: number, lang: Language) {
  const { decisions, replies } = rec.lines[line]
  const move = (decisions ?? replies)?.[index]?.move
  if (!move) return lang.t('Architect')
  const step = rec.reviews[line]?.steps?.find(s => s.rule === index)
  return lang.translate(step?.caption ?? moveMessage(move))
}

export function context(at: PuzzleMoment, lang: Language, includeTurn = true) {
  const { t } = lang
  const name = at.ice || at.focus
  const card = name && cards[name] && cardLabel(lang.card(cards[name]).title)
  return [includeTurn && lang.translate(puzzleTurnMessage(at.turn)),
    at.clicks !== undefined ? t('Clicks') + ' ' + at.clicks : at.window && t(stops[at.window]),
    at.server && siteTitle(at.server, t).replace(/ (\d+)$/, '\u00a0$1'),
    [card, at.position && '#' + at.position].filter(Boolean).join('\u00a0'),
    at.occurrence > 1 && '×' + at.occurrence,
  ].filter(Boolean).join(' · ')
}

export function removeRule(rec: Recorder, i: number, index = rec.index) {
  const lines = rec.lines.slice()
  const line = lines[index]
  const decisions = line.decisions?.filter((_, j) => i !== j)
  const replies = line.replies?.filter((_, j) => i !== j)
  lines[index] = decisions ? { ...line, decisions }
    : replies?.length ? { ...line, replies } : { moves: line.moves }
  return lines
}

export type ReplyForm = { branch?: boolean; picked?: string; extra?: ReplyOffer['options'][number]; when?: PuzzleDecision['when']; repeat?: boolean; bundled?: boolean }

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

export function Replies({ rec, draft, form, set, close, cancel }: {
  rec: Recorder; draft: PublishedPuzzle; form: ReplyForm; set: (form: ReplyForm) => void; close: () => void; cancel: () => void
}) {
  const lang = useLanguage(), { t, translate } = lang
  const art = useCardArt()
  const { board, lines, index, play, busy, cursor, capture, setCapture } = rec
  const { step, options: offered, selected, board: full } = board!.offer!
  const { extra } = form
  const options = extra && !offered.some(o => o.key === extra.key) ? [extra, ...offered] : offered
  const { at, rule } = step
  const line = lines[index]
  const legacy = actionRepliesOnly(draft)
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
  const check = useEvaluation(rec, when)
  const conflict = !legacy && check?.evaluation?.matches === false
  const checking = pending(!!when && !check?.evaluation)
  const hasRest = cursor < line.moves.length || rule !== undefined || !!rec.review?.view.winner
  const changed = picked !== initial && (!!choice || !!existing?.move)
  const other = lines.flatMap((l,i) => {
    const n = l.decisions?.findIndex(d => momentKey(d.at) === momentKey(at)) ?? -1
    return i !== index && n >= 0 ? [{ i, n, d: l.decisions![n] }] : []
  })
  const fork = (form.branch || hasRest && changed) && lines.length < 8
  const inserting = rule === undefined || board?.steps?.some(s => s.rule === rule)
  const max = inserting && (line.decisions ?? line.replies ?? []).length >= 24
  const unavailable = visibleLimit(max || form.bundled || ((legacy || !!picked) && !choice), 'selection')
  const side = t(draft.side === 'runner' ? 'Corp' : 'Runner')
  const detail = context(at, lang, false)
  const target = at.ice || at.focus
  const stop = (board!.steps?.length ?? 0) + 1
  const commit = (branching: boolean) => {
    const decision: PuzzleDecision = { at, ...(choice && {move: choice.move}), ...(when && {when}), ...(repeat && {repeat: true}) }
    const change = recordReply(draft, index, board!, decision, branching, rec.reviews)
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
      <div><small>{side} · {lang.translate(puzzleTurnMessage(at.turn))}{lines.length > 1 && ' · ' + t('Line {n}', { n: index + 1 })}</small>
        {detail && <strong>{detail}</strong>}
        <span>{t(rule === undefined || existing && !existing.move ? 'Architect' : 'Recorded')} · {richText(translate(step.caption))}</span>
      </div>
      <button onClick={close} aria-label={t('View board')} title={t('View board')}><Icon name="watch" /><span>{t('View board')}</span></button>
    </div>
    {form.branch && <p>{t('Choose a reply for the new line.')}</p>}
    {canEdit ? <>
      {board?.view.funding && <div className="pbFlow">
        <button onClick={close}>{t('Choose credit sources')} <Icon name="chevron" /></button>
      </div>}
      <ReplyChoices options={options} picked={picked}
        architect={!legacy && (!!form.branch || hasRest || lines.length > 1 || !!when || repeat || !picked)}
        choose={picked => set({ ...form, picked, bundled: false })} />
      {form.bundled && <p role="alert" className="pbWarn">{t('Choose one action at a time from the reply list.')}</p>}
      {at.window === 'approach-ice' && at.copy && <label className="pbRepeat">
        <input type="checkbox" checked={repeat} onChange={e => set({ ...form, repeat: e.currentTarget.checked })} />
        {t('On later approaches too')}
      </label>}
      {canCondition && <div>
        {when && <span className="pbCap">{t(legacy ? 'Prefer when' : 'Only when')}</span>}
        <ConditionEditor puzzle={draft} board={full} condition={when} evaluation={check?.evaluation}
          onChange={when => set({ ...form, when })} />
        {check?.error && <p role="alert" className="pbWarn">{lang.diagnostic(check.error)}</p>}
      </div>}
      {other.length > 0 && <div className="pbOthers">
        <span className="pbCap">{t('Other replies here')}</span>
        {other.map(({ i, n, d }) => <p key={i}><b>{t('Line {n}', { n: i + 1 })}</b> · {d.when ? conditionSummary(d.when, lang) :
          t('Otherwise')} · {replyName(rec, i, n, lang)}</p>)}
        <p>{lines.some(l => l.defense)
          ? t('Matching conditions come first. In a tie, winning lines take priority.')
          : t('Matching conditions come first. Ties rotate on restart.')}</p>
      </div>}
      {max || changed && lines.length === 8 ? <p>{t('Up to 8 lines and 24 replies per line.')}</p>
        : conflict ? <p className="pbWarn">{t('This opening misses the condition. Replay from an earlier move.')}</p>
        : form.branch ? null
        : hasRest && !changed ? <p>{t('Choose a different reply to branch here.')}</p>
        : fork && <p>{t('Keep this line and record another reply from here.')}</p>}
      {when && !legacy && <p>{t('When no reply applies, Architect decides.')}</p>}
      <div className="pbFlow">
        {fork && <button className="pbPrimary" disabled={busy || checking || unavailable} onClick={() => commit(true)}>
          <Icon name="branch" />{t('Branch here')}</button>}
        {form.branch ? <button title={t('Return to move log')} onClick={cancel}>{t('Cancel')}</button> :
          <button className={fork ? '' : 'pbPrimary'} disabled={busy || checking || unavailable}
          onClick={() => commit(false)}>{t(conflict ? 'Apply and replay' : hasRest ? 'Update this line' : 'Record reply')}</button>}
        {!form.branch && rule !== undefined && <button disabled={busy} onClick={() => {
          close()
          void play(cursor, undefined, { lines: removeRule(rec, rule) })
        }}>{t('Remove reply')}</button>}
      </div>
    </> : <p>{t('These imported plans control actions between turns.')}</p>}
    {!form.branch && rule === undefined && <div className="pbFlow pbDelegate">
      {capture && <button disabled={busy} onClick={() => skip(false)}>{t('Let Architect choose')}</button>}
      <button disabled={busy} onClick={() => skip(true)}>{t('Let Architect finish')}</button>
    </div>}
  </div>
}
