import { visibleLimit } from '../disabled.ts'
import { puzzleTurnMessage } from '../../puzzles/messages.ts'
import { actionRepliesOnly } from '../../puzzles/author.ts'
import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import { moveMessage } from '../../engine/playbackMove.ts'
import { rival } from '../../protocol.ts'
import { alignTimeline, timeline, type TimelineStep } from '../../puzzles/timeline.ts'
import { idOf, type PublishedPuzzle } from '../../puzzles/types.ts'
import { stableJSON } from '../../stableJSON.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { DisabledButton } from '../DisabledButton.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Icon, richText } from '../shared.tsx'
import { conditionSummary } from './ConditionEditor.tsx'
import { context, type Recorder } from './Replies.tsx'
import type { Inspect } from './Solution.tsx'
import './moveLog.css'

type Props = {
  draft: PublishedPuzzle
  rec: Recorder
  index: number
  select: (line: number) => void
  choose: (step: TimelineStep | undefined, intent: Inspect) => void
}
const scripted = (s?: TimelineStep) => s?.kind === 'opponent' && !!(s.decision?.move || s.legacy)
const test = (s?: TimelineStep) => s?.kind === 'opponent' ? s.decision?.when ?? s.preferWhen : undefined

export function MoveLog({ draft, rec, index, select, choose }: Props) {
  const lang = useLanguage(), { t, translate } = lang
  const art = useCardArt()
  const { lines, board, reviews, busy } = rec
  const log = useRef<HTMLDivElement>(null)
  const detail = useRef<HTMLElement>(null)
  const [compare, setCompare] = useState(false)
  const [peer, setPeer] = useState(index === 0 ? 1 : 0)
  const [changing, change] = useState(false)
  const [first, pickFirst] = useState<number>()
  const multi = lines.length > 1
  const who = (s?: TimelineStep) => s?.kind === 'opponent' ? rival(draft.side) : draft.side
  const lineName = (n: number) => t('Line {n}', {n: n + 1})
  const sideName = (s?: TimelineStep) => t(who(s) === 'corp' ? 'Corp' : 'Runner')
  const source = (s: TimelineStep) => t(scripted(s) ? 'Recorded' : 'Architect')
  const caption = (s?: TimelineStep) => !s ? t('Starting position')
    : translate(s.kind === 'solver' ? s.state?.caption ?? moveMessage(s.move) : s.step.caption)

  const tracks = useMemo(() => lines.map((line, i) => {
    const current = i === rec.index && rec.mode === 'record' ? board : undefined
    const review = reviews[i]
    // A replay at the cursor can have one more unresolved offer than a partial review.
    const extra = current?.offer && (current.steps?.length ?? 0) >= (review?.steps?.length ?? 0)
    return timeline(line, extra ? current : review ?? current)
  }), [draft, reviews, rec.index, rec.mode, board])
  const signals = useMemo(() => tracks.map(rows => {
    const keys = new Map(rows.filter(s => s.kind === 'opponent').map(s =>
      [s, stableJSON([s.step.at, s.step.caption, s.decision, s.legacy, s.preferWhen])]))
    return { keys, present: new Set(keys.values()) }
  }), [tracks])
  const active = tracks[index]
  const pair = [Math.min(index, peer), Math.max(index, peer)]
  const aligned = useMemo(() => multi && compare ? alignTimeline(tracks[pair[0]], tracks[pair[1]]) : undefined,
    [tracks, compare, pair[0], pair[1]])
  const common = useMemo(() => {
    if (!multi) return 0
    const n = tracks[0].findIndex((s, j) => tracks.some(rows => stableJSON(rows[j]) !== stableJSON(s)))
    return n === -1 ? tracks[0].length : n
  }, [tracks])
  const shared = aligned?.shared.length ?? common
  const [position, setPosition] = useState(() => {
    if (rec.mode === 'record' && index === rec.index && !board?.view.winner) {
      const cursor = active.findIndex(s => board?.offer ? s.kind === 'opponent' && s.stop === board.steps?.length
        : s.kind === 'solver' && s.after === rec.cursor + 1)
      return cursor < 0 ? active.length - 1 : cursor
    }
    const reply = active.findIndex((s, i) => i >= common && s.kind === 'opponent')
    return reply < 0 ? Math.min(common, active.length - 1) : reply
  })
  const pos = Math.min(position, active.length - 1)
  const step = active[pos]
  const state = step?.state
  const condition = test(step)
  const card = cards[state?.card ?? idOf(draft[who(step)].identity)]
  const invalid = (s: TimelineStep, n: number) => s.kind === 'solver' && s.after > (reviews[n]?.validCount ?? 0)
  const firstInvalid = (reviews[index]?.validCount ?? 0) + 1
  const blocked = step?.kind === 'solver' && step.after > firstInvalid
  function inspect(intent: 'board' | 'branch') {
    const board = intent === 'board'
    const label = t(board ? 'View board' : 'Branch here')
    const className = board ? 'pbViewBoard' : 'pbFork'
    const content = <><Icon name={board ? 'watch' : 'branch'} /><span>{label}</span></>
    return blocked && !busy
      ? <DisabledButton className={className} label={label} reason={t('Fix move #{n} first.', { n: firstInvalid })}>{content}</DisabledButton>
      : <button className={className} disabled={busy} onClick={() => choose(step, intent)} aria-label={label}
          title={board ? label : undefined}>{content}</button>
  }
  const legacy = actionRepliesOnly(draft)
  const canFork = lines.length < 8 && (!legacy || step?.kind === 'opponent' && !!step.legacy)

  useLayoutEffect(() => {
    function reveal(list: Element | null, selector: string) {
      const button = list?.querySelector(selector)
      if (!list || !button) return
      const box = list.getBoundingClientRect(), item = button.getBoundingClientRect()
      if (item.top < box.top || item.bottom > box.bottom)
        list.scrollTop += item.top - box.top - (box.height - item.height) / 2
    }
    if (log.current) {
      reveal(log.current, '[aria-current]')
      reveal(log.current.previousElementSibling, '[aria-pressed=true]')
    }
  }, [index, pos, compare, changing])

  function activate(i: number, p: number) {
    if (index !== i) {
      select(i)
      setPeer(index)
    }
    setPosition(p)
  }
  function lineButton(i: number) {
    const rows = tracks[i]
    const other = signals[i === index ? peer : index]
    const diff = rows.find(s => s.kind === 'opponent' && !other?.present.has(signals[i].keys.get(s)!))
    const label = diff ?? rows[shared] ?? rows.at(-1)
    const result = reviews[i]
    const status = result?.verified ? t(lines[i].defense ? 'Replies verified' : 'Solution verified') :
      result?.error ? t('Needs edits') : t('In progress')
    return <button key={i} value={i} disabled={busy} aria-pressed={i === (changing ? first : index)}
      aria-label={[lineName(i), status, caption(label)].join(' · ')} onClick={() => {
        if (changing) {
          if (first === undefined || first === i) { pickFirst(first === i ? undefined : i); return }
          select(first)
          setPeer(i)
          setPosition(alignTimeline(tracks[first], tracks[i]).shared.length)
          change(false)
        } else if (index !== i) {
          const match = aligned?.rows.find(row => row.includes(step))?.[pair.indexOf(i)]
          activate(i, pos < shared ? pos : match ? rows.indexOf(match) : label ? rows.indexOf(label) : -1)
        }
      }}>
      <strong>{lineName(i)}<span title={status} className={result?.error ? 'pbWarn' : result?.verified ? 'pbOk' : ''}>
        <Icon name={result?.verified ? 'check' : result?.error ? 'interrupt' : 'edit'} /></span></strong>
      <span>{lines[i].defense && t('Opponent replies only') + ' · '}{richText(caption(label))}</span>
    </button>
  }
  function move(i: number, s?: TimelineStep) {
    const opponent = s?.kind === 'opponent'
    const when = test(s)
    const warn = s && (invalid(s, i) || opponent && s.step.mismatch)
    const last = s && s === tracks[i].at(-1) && reviews[i]?.verified
    return <button disabled={busy} className={'pbLogStep ' + who(s) + (opponent && !scripted(s) ? ' pbAI' : '')}
      data-line={i} data-solver={opponent ? undefined : s?.after ?? 0}
      data-stop={opponent ? s.stop : undefined}
      aria-current={index === i && step === s ? 'step' : undefined}
      onClick={() => {
        activate(i, s ? tracks[i].indexOf(s) : -1)
        requestAnimationFrame(() => detail.current?.scrollIntoView({block:'nearest'}))
      }}>
      <b>{opponent ? <Icon name={scripted(s) ? 'lock' : 'outlineDiamond'} /> : s?.after ?? '–'}</b>
      <span>{richText(caption(s))}
        {opponent && <small>{scripted(s) ? sideName(s) + ' · ' + source(s) : source(s)}
          {when && ' · ' + conditionSummary(when, lang)}</small>}
      </span>
      {(warn || last) && <i className={warn ? 'pbWarn' : 'pbOk'}><Icon name={warn ? 'interrupt' : 'check'} /></i>}
    </button>
  }
  const header = (s?: TimelineStep) => s?.state &&
    t(s.state.active === 'runner' ? 'Runner' : 'Corp') + ' · ' + translate(puzzleTurnMessage(s.state.turn))
  const path = aligned ? active.slice(0,shared) : active
  return <section className="pbMoveLog">
    {multi && <div className="pbModes">
      <ChoiceGroup role="group" aria-label={t('Solution')} value={compare}>
        <button aria-pressed={!compare} onClick={() => { setCompare(false); change(false) }}>
          <Icon name="log" />{t('Move log')}</button>
        <button aria-pressed={compare} onClick={() => setCompare(true)}><Icon name="swap" />{t('Compare lines')}</button>
      </ChoiceGroup>
      {compare && lines.length > 2 && <button aria-expanded={changing} onClick={() => { pickFirst(undefined); change(!changing) }}>
        {t(changing ? 'Cancel' : 'Change lines')}</button>}
    </div>}
    {changing ? <><p>{t('Choose two lines to compare.')}</p>
      <div className="pbLines">{lines.map((_,i) => lineButton(i))}</div></>
    : <div className="pbLogLayout">
      <div className="pbTrack">
        {multi && <div className={'pbLines' + (!compare && lines.length > 2 ? ' pbMany' : '')}>
          {(compare ? pair : lines.map((_,i) => i)).map(lineButton)}
        </div>}
        <div ref={log} className="pbLog" role="group" aria-label={t('Move log')}>
          {move(index)}
          {path.map((s, j) => <div key={j}>
            {(!j || header(path[j-1]) !== header(s) || j === shared) && <div className="pbTurn">
              {j === shared && shared > 0 && <Icon name="branch" />}
              {[header(s), j < shared ? t('Shared opening') : multi && lineName(index)].filter(Boolean).join(' · ')}
            </div>}
            {move(index, s)}
          </div>)}
          {aligned && aligned.rows.map((row, j) => <div key={j} className="pbPair">
            {!j && pair.map(i => <div className="pbTurn" key={i}><Icon name="branch" />{lineName(i)}</div>)}
            {row.map((s, col) => <div key={col} className="pbCell">
              {s ? move(pair[col], s) : <span aria-hidden="true">–</span>}
            </div>)}
          </div>)}
        </div>
      </div>
      <aside className={'pbInspector ' + who(step)} ref={detail}>
        <div className="pbInspection" aria-live="polite">
          {card && <div className="pbInspectArt" style={{ backgroundImage: 'url(' + art(card.art) + ')' }}>
            <img src={art(card.art)} alt="" />
          </div>}
          <div className="pbInspectionText">
            <small>{[multi && lineName(index), sideName(step), step && (step.kind === 'solver' ?
              (state ? translate(puzzleTurnMessage(state.turn)) + ' · ' : '') + '#' + step.after : source(step))].filter(Boolean).join(' · ')}</small>
            <strong>{richText(caption(step))}</strong>
            {step?.kind === 'opponent' && <p>{context(step.step.at,lang)}</p>}
            {condition && <p className={step?.kind === 'opponent' && step.step.mismatch ? 'pbWarn' : ''}>
              {t(step?.kind === 'opponent' && step.preferWhen ? 'Prefer when' : 'Only when')} · {conditionSummary(condition, lang)}
            </p>}
            {step?.kind === 'opponent' && step.decision?.repeat && <p>{t('On later approaches too')}</p>}
            {step && invalid(step,index) && <p className="pbWarn">{t('Needs edits')}</p>}
          </div>
        </div>
        {(state || !step) && <div className="pbBalances">
          {step && <span>{t('Before this move')}</span>}
          <b className="runner">{t('Runner')} {richText((state?.runner ?? draft.runner.credits) + '₡')}</b>
          <b className="corp">{t('Corp')} {richText((state?.corp ?? draft.corp.credits) + '₡')}</b>
        </div>}
        <div className="pbStepTools">
          <button aria-label={t('Previous')} disabled={visibleLimit(pos < 0, 'position')} onClick={() => setPosition(pos-1)}><Icon name="previous" /></button>
          <button aria-label={t('Next')} disabled={visibleLimit(pos+1 >= active.length, 'position')} onClick={() => setPosition(pos+1)}><Icon name="chevron" /></button>
          {inspect('board')}
          {step?.kind === 'opponent' && <button disabled={busy} onClick={() => choose(step,'edit')} aria-label={t('Edit reply')} title={t('Edit reply')}>
            <Icon name="edit" /><span>{t('Edit reply')}</span></button>}
          {canFork && inspect('branch')}
        </div>
        <p>{lines.length === 8 ? t('Up to 8 lines and 24 replies per line.') : !canFork ?
          t('These imported plans control actions between turns.') : t('Start a new line before this move. The original stays intact.')}</p>
      </aside>
    </div>}
  </section>
}
