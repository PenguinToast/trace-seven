import { actionRepliesOnly, hasRecording } from '../../puzzles/author.ts'
import { useState } from 'react'
import { moveMessage } from '../../engine/playbackMove.ts'
import { branchBefore, type TimelineStep } from '../../puzzles/timeline.ts'
import type { PublishedPuzzle } from '../../puzzles/types.ts'
import { Icon, richText } from '../shared.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { context, removeRule, type Recorder } from './Replies.tsx'
import { MoveLog } from './MoveLog.tsx'

export type Inspect = 'edit' | 'branch' | 'board'
type Props = {
  draft: PublishedPuzzle
  rec: Recorder
  inspect: (step: Extract<TimelineStep, {kind: 'opponent'}>, index: number, intent: Inspect) => void
  close: () => void
  share: () => void
  edit: (to?: 'notes' | 'goal') => void
  download: () => void
}

export function Solution({ rec, draft, close, inspect, edit: toEditor, share, download }: Props) {
  const lang = useLanguage(), { t, translate } = lang
  const { lines, busy, reviews, play, previous, verified } = rec
  // Browsing either column leaves the board and saved recording alone.
  const [selected, select] = useState(rec.index)
  const [confirm, setConfirm] = useState(false)
  const [version, reset] = useState(0)
  const index = Math.min(selected, lines.length - 1)
  const line = lines[index]
  const review = reviews[index]
  const issue = review?.error
  const validated = review?.validCount ?? 0
  const editing = rec.mode === 'edit'
  const noteLabel = t('Intel &') + ' ' + t('Hints')
  const recorded = lines.some(hasRecording) || lines.length > 1 || !!rec.board?.offer
  const needsWin = lines.every(l => l.defense)
  const scripted = (line.decisions ?? line.replies)?.some(rule => rule.move)
  const status = review?.verified ? t(line.defense ? 'Replies verified' : 'Solution verified') : issue ? t('Needs edits') :
    recorded ? t('In progress') : t('Record solution')

  function seek(position: number, i = index) {
    close()
    void play(position, undefined, { index: i })
  }
  function choose(step: TimelineStep | undefined, intent: Inspect) {
    if (step?.kind === 'opponent') return inspect(step, index, intent)
    if (intent === 'branch') {
      const fork = branchBefore(draft, index, step)
      rec.setCapture(true)
      close()
      void play(fork.lines[fork.index].moves.length, undefined, fork)
    } else seek(step ? step.after - 1 : 0)
  }
  function selectLine(i: number) {
    select(i)
    setConfirm(false)
  }
  async function restore() {
    await rec.restore()
    selectLine(previous!.index)
    reset(version + 1)
  }
  function remove() {
    const next = lines.filter((_, n) => n !== index)
    if (next.length === 1 && next[0].preferWhen) next[0] = { ...next[0], preferWhen: undefined }
    selectLine(0)
    void play(next[0].moves.length, undefined, { index: 0, lines: next })
  }
  const missingDetails = issue && ['Check the starting intel.', 'Add a title to your puzzle.'].includes(issue.key)
  return <div className="pbSolution">
    <header className="pbSolutionHead">
      <h2 className="pbDialogHeading">{t('Solution')}</h2>
      <div className={'pbLineTitle ' + (review?.verified ? 'pbOk' : issue ? 'pbWarn' : '')} role="status">
        <Icon name={review?.verified ? 'check' : issue ? 'interrupt' : 'log'} /><strong>{status}</strong>
      </div>
    </header>
    {issue && <p>{richText(translate(issue))}</p>}
    {(line.defense || scripted && review?.view.winner !== draft.side) && <div>
      <label className="pbRepeat">
        <input type="checkbox" checked={!!line.defense} disabled={busy}
          aria-describedby="pb-defense-help" onChange={e => rec.setDefense(index, e.target.checked)} />
        {lines.length > 1 && t('Line {n}', {n:index+1}) + ' · '}{t('Opponent replies only')}
      </label>
      <p id="pb-defense-help">{t('Use these replies even if this line never reaches the goal. Watch solution will skip it.')}</p>
    </div>}
    {recorded && <MoveLog key={lines.length + '-' + version} draft={draft} rec={rec}
      index={index} select={selectLine} choose={choose} />}
    {(line.decisions ?? line.replies ?? []).map((rule, i) => !review?.steps?.some(s => s.rule === i) &&
      <div className="pbOrphan" key={i}>
        <strong>{t('No matching decision')}</strong>
        <span>{'at' in rule && context(rule.at, lang)} · {rule.move ? translate(moveMessage(rule.move)) : t('Architect')}</span>
        <button disabled={busy} onClick={() => play(0, undefined, {index, lines:removeRule(rec,i,index)})}>
          {t('Remove reply')}</button>
      </div>)}
    {!verified && (lines.length > 1 || needsWin) && <p>{t('To publish, verify every line and include at least one win.')}</p>}
    {!recorded && <p>{t('Only the opponent’s decisions are fixed. Players can find their own solution.')}</p>}
    <div className="pbFlow pbManage">
      {verified ? <button onClick={share} disabled={busy} className="pbPrimary">{t('Publish puzzle')}</button>
        : needsWin && review?.verified && lines.length < 8 && !actionRepliesOnly(draft)
          ? <button className="pbPrimary" disabled={busy} onClick={() => choose(undefined, 'branch')}>{t('Record solution')}</button>
        : review?.verified ? <button className="pbPrimary" disabled={busy} onClick={() => {
          const index = lines.findIndex((_, i) => !rec.reviews[i]?.verified)
          if (index < 0) seek(0)
          else if (reviews[index]?.error) { selectLine(index); reset(version + 1) }
          else seek(reviews[index]?.validCount ?? 0, index)
        }}>{t('Resume recording')}</button>
        : missingDetails ? <button className="pbPrimary" onClick={() => toEditor(draft.title.trim() ? 'notes' : 'goal')}>
            {draft.title.trim() ? noteLabel : t('Goal & setup')}
          </button>
        : <button disabled={busy} onClick={() => seek(review?.view.winner ? Math.max(0, validated - 1) : validated)}
            className="pbPrimary">{validated || hasRecording(line) ? t('Resume recording') : t('Record solution')}</button>}

      {validated > 0 && <button onClick={() => seek(0)} disabled={busy}>{t('Play from start')}</button>}
      {!editing && <button onClick={() => toEditor()} disabled={busy}>{t('Edit position')}</button>}
      {previous && <button disabled={busy} onClick={restore}>{t('Restore previous line')}</button>}
      {lines.length > 1 && !confirm && <button disabled={busy} title={t('Remove line')} aria-label={t('Remove line')}
        onClick={() => setConfirm(true)}><Icon name="delete" />{t('Line {n}', {n:index+1})}</button>}
      {confirm && <><button disabled={busy} className="pbWarn" onClick={remove}>{t('Remove line')} · {index + 1}</button>
        <button onClick={() => setConfirm(false)}>{t('Cancel')}</button></>}
    </div>
    <div className="pbExport"><button onClick={download} disabled={busy}><Icon name="download" />{t('Download JSON')}</button>
      <small>{t('Includes hidden cards and every recorded line.')}</small></div>
  </div>
}
