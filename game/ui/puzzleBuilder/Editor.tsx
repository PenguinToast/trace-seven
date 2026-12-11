import { useMemo, useState, type ReactNode } from 'react'
import { moveMessage } from '../../engine/playbackMove.ts'
import { isId, nextRemote, owner, zoneNames } from '../../puzzles/editorZones.ts'
import { puzzleListing } from '../../puzzles/listing.ts'
import { puzzleGoalMessage, puzzleIntelRow } from '../../puzzles/messages.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { puzzleServerLimit, type PublishedPuzzle, type Puzzle, type PuzzleZone } from '../../puzzles/types.ts'
import { rival, type BoardPlan, type Snapshot } from '../../protocol.ts'
import type { View } from '../../types.ts'
import { puzzleZone } from '../../puzzles/zones.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Icon, Modal, richText } from '../shared.tsx'
import { Table } from '../table/Table.tsx'
import { Goal, Notes } from './Settings.tsx'
import { Zones } from './Zones.tsx'
import { useRecorder, type RecorderProps } from './useRecorder.ts'
import './editor.css'

type Props = RecorderProps & {
  back: () => void
  publish: (draft: PublishedPuzzle) => void
  status?: ReactNode
}

function locate(draft: Puzzle, view: View, uid: string) {
  for (const zone of zoneNames(draft)) {
    const [name, server] = zone.split('.')
    const cards = isId(zone) ? [view[owner(zone)].identity] : puzzleZone(view, name as PuzzleZone, server)
    const index = cards?.findIndex(c => typeof c !== 'string' && c.uid === uid) ?? -1
    if (index >= 0) return { zone, index }
  }
}

function listing(p: Puzzle) {
  // Moving a card can temporarily invalidate a previously chosen intel range.
  try { return puzzleListing(p) }
  catch { return puzzleListing({ ...p, intel: [] }) }
}

type Dialog = 'zones' | 'goal' | 'notes' | 'solution' | ''

export function Editor(props: Props) {
  const { draft, back, publish } = props
  const { t, translate, diagnostic } = useLanguage()
  const { board, mode, cursor, branch, busy, review, previous, history, error, fail, edit, play, show, replaceLine, finishEdits } = useRecorder(props)
  const [dialog, open] = useState<Dialog>('')
  const [zone, setZone] = useState('rig')
  const [slot, setSlot] = useState<number | null>(null)
  const [revealed, reveal] = useState(0)
  const [flipped, flip] = useState(false)
  const editing = mode === 'edit', recording = mode === 'record'
  const seat = editing && flipped ? rival(draft.side) : draft.side
  const solver = t(draft.side === 'corp' ? 'Corp' : 'Runner')
  const viewLabel = t('{0} view', { 0: solver })
  const noteLabel = t('Intel &') + ' ' + t('Hints')
  const position = useMemo(() => listing(draft), [draft])
  const length = draft.moves.length
  const validated = review?.validCount ?? 0
  const verified = !!review?.verified
  const issue = review?.error
  const status = verified ? t('Solution verified') : issue ? t('Needs edits') :
    length ? t('In progress') : t('Record solution')
  const actionLabel = verified || issue ? t('Review moves') : length ? t('Resume recording') : t('Record solution')
  const pending = dialog === 'zones' && !zoneNames(draft).includes(zone)
  const title = pending ? t('Create Server {n}', { n: zone.split('.remote')[1] })
    : dialog === 'zones' ? t('Cards & zones') : dialog === 'notes' ? noteLabel
    : dialog === 'goal' ? t('Goal & setup') : t('Solution')

  function close() {
    open('')
    finishEdits()
  }
  function openZone(name: string, index: number | null = null) {
    setZone(name)
    setSlot(index)
    open('zones')
  }
  function change(p: Puzzle, undo = false) {
    if (p.side !== draft.side) flip(false)
    edit(p, undo)
  }
  function toEditor(next: Dialog = '') {
    open(next)
    void show()
  }
  function seek(n: number) {
    open('')
    if (!recording) reveal(0)
    return play(n)
  }
  function command(key: string, plan?: BoardPlan) {
    if (key === 'undo') return seek(Math.max(0, cursor - 1))
    if (key === 'reset-puzzle') return seek(0)
    return play(cursor, { key, plan })
  }
  function share() {
    if (!verified || busy) return
    open('')
    publish(draft)
  }
  function download() {
    if (!verified || busy) return
    const blob = new Blob([JSON.stringify(draft, null, 2)], { type: 'application/json' })
    const link = document.createElement('a')
    link.download = draft.id + '.json'
    link.href = URL.createObjectURL(blob)
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 2000)
  }
  const action = verified || issue ? () => open('solution') : () => seek(length)
  const header = <header className="pbNav">
    <button className="pbTitle" disabled={busy} onClick={back} aria-label={t('My puzzles')}>
      <Icon name="back" /><span><small>{t('Puzzle builder')}</small>
        <strong dir="auto">{draft.title || t('Untitled puzzle')}</strong>
      </span>
    </button>
    {props.status}
    <div className="pbNavActions">
      {editing && <button aria-label={t('Undo edit')} title={t('Undo edit')} disabled={!history.length || busy}
        onClick={() => change(history.at(-1)!, true)}><Icon name="undo" /></button>}
      {editing
        ? <button disabled={busy} onClick={() => show(draft, 'preview')} aria-label={viewLabel} title={viewLabel}>
            <Icon name="watch" /><span className="pbWide">{viewLabel}</span>
          </button>
        : <button disabled={busy} onClick={() => toEditor()} aria-label={t('Edit position')} title={t('Edit position')}>
            <Icon name="edit" /><span className="pbWide">{t('Edit position')}</span>
          </button>}
      {recording
        ? <button className={board?.verified ? 'pbVerified' : 'pbActive'} disabled={busy} onClick={() => open('solution')} aria-label={t('Review moves')}>
            {board?.verified ? <Icon name="check" /> : <i className="pbDot" />}
            <span className="pbWide">{t('Moves')}</span>{cursor < length ? cursor + '/' + length : cursor}<Icon name="log" />
          </button>
        : <button className="pbPrimary" disabled={busy} onClick={action} aria-label={actionLabel}>
            {verified ? <Icon name="check" /> : issue ? <Icon name="interrupt" /> : <i className="pbDot" />}
            <span className="pbWide">{actionLabel}</span>
            <span className="pbNarrow">{t(verified || issue ? 'Review' : length ? 'Continue' : 'Record')}</span>
          </button>}
      {recording && cursor < validated &&
        <button disabled={busy} aria-label={t('Next move')} onClick={() => seek(cursor + 1)}><Icon name="chevron" /></button>}
    </div>
  </header>

  const panel = <aside className="desk pbDesk">
    <div className="pbBlock">
      <button className="pbGoal" disabled={!editing} onClick={() => open('goal')} aria-label={editing ? t('Goal & setup') : undefined}>
        <span className="pbCap"><Icon name="target" />{solver} · {t('Goal')}{editing && <Icon name="edit" />}</span>
        <strong>{translate(puzzleGoalMessage(draft))}</strong>
        <small>{(draft.turns ?? 1) === 1 ? t('This turn') : t('{n} turns', { n: draft.turns! })} · {t('Clicks')} {draft.clicks}</small>
      </button>
      {editing ? <>
        <div className="pbBuild">
          <h3>{t('Starting position')}</h3>
          <div className="pbInsert">
            <button onClick={() => openZone(seat === 'runner' ? 'rig' : 'hq')}><Icon name="plus" />{t('Add cards')}</button>
            <button onClick={() => flip(!flipped)}><Icon name="swap" />{t('Flip board')}</button>
          </div>
          <p>{t('Select a card, pile or player stat to edit it.')}</p>
        </div>
        <div className="pbRows">
          <button className="pbListBtn" onClick={() => open('notes')}><Icon name="hint" />{noteLabel}<Icon name="chevron" /></button>
          <button className="pbListBtn" disabled={busy} onClick={() => open('solution')}>
            <Icon name={verified ? 'check' : issue ? 'interrupt' : 'log'} />
            <span>{t('Solution')}</span>
            <small className={verified ? 'pbOk' : issue ? 'pbWarn' : ''}>{length ? issue ? t('Needs edits') : length : ''}</small>
            <Icon name="chevron" />
          </button>
        </div>
        {verified && <button className="pbPublish pbPrimary" onClick={share} disabled={busy}>{t('Publish puzzle')}</button>}
      </> : <div className="pbPreview">
        <h3>{viewLabel}</h3>
        {position.intel.map((fact, i) => {
          const row = puzzleIntelRow(fact)
          return <p key={i}>{typeof row === 'string' ? row : translate(row.label) + ' · ' + translate(row.value)}</p>
        })}
      </div>}
    </div>
  </aside>

  const missingDetails = issue && review.view.winner === draft.side && validated === length
  const solution = dialog === 'solution' && <div className="pbSolution">
    <div className={'pbLineTitle ' + (verified ? 'pbOk' : issue ? 'pbWarn' : '')} role="status">
      <Icon name={verified ? 'check' : issue ? 'interrupt' : 'log'} /><strong>{status}</strong>
    </div>
    {issue && <p>{richText(translate(issue))}</p>}
    {length > 0 ? <>
      <p>{t('Choose a move to continue from there. A different move replaces the rest of the recording.')}</p>
      <ol>{[t('Starting position'), ...draft.moves.map(m => translate(moveMessage(m)))].map((caption, i) =>
        <li key={i}><button disabled={busy || i > validated} aria-current={recording && i === cursor ? 'step' : undefined}
          onClick={() => seek(i)}>
          <b>{i || '–'}</b><span>{richText(caption)}</span><Icon name={i === length && verified ? 'check' : i > validated ? 'interrupt' : 'chevron'} />
        </button></li>)}</ol>
    </> : <p>{t('Play the solution on the board. Architect plays the other side.')}</p>}
    <div className="pbFlow">
      {verified ? <button onClick={share} disabled={busy} className="pbPrimary">{t('Publish puzzle')}</button>
        : missingDetails ? <button className="pbPrimary" onClick={() => toEditor(draft.title.trim() ? 'notes' : 'goal')}>
            {draft.title.trim() ? noteLabel : t('Goal & setup')}
          </button>
        : <button disabled={busy} onClick={() => seek(review?.view.winner ? Math.max(0, validated - 1) : validated)}
            className="pbPrimary">{validated ? t('Resume recording') : t('Record solution')}</button>}
      {verified && <button onClick={download} disabled={busy}><Icon name="download" />{t('Download JSON')}</button>}
      {validated > 0 && <button onClick={() => seek(0)} disabled={busy}>{t('Play from start')}</button>}
      {!editing && <button onClick={() => toEditor()} disabled={busy}>{t('Edit position')}</button>}
      {previous && <button onClick={() => replaceLine(previous)} disabled={busy}>{t('Restore previous line')}</button>}
    </div>
  </div>

  const snap: Snapshot | undefined = board && {
    brief: { id: draft.id, title: draft.title, at: 0, side: draft.side, revision: cursor, branch,
      shared: false, share: false, rematch: false, level: 2, puzzle: draft.id, winner: board.view.winner },
    view: editing ? { ...board.view, side: seat } : board.view,
    decklist: puzzleDecks(draft)[draft.side].cards, undo: cursor > 0, perspective: editing ? 'omni' : undefined,
  }
  return <div className={'screen tablePage pbApp ' + mode}>
    {header}
    {error && <div role="alert" className="pbError"><span>{diagnostic(error)}</span>
      <button aria-label={t('Close')} onClick={() => fail(undefined)}><Icon name="close" /></button>
    </div>}
    {snap ? <Table key={mode + branch} snap={snap} result={null} command={recording ? command : undefined} waiting={busy}
      puzzle={{ position, library: back, review: () => open('solution'), statsButton: null, hintsButton: null,
        revealed, reveal, complete: false }}
      editor={{
        panel: !recording ? panel : undefined,
        position: !editing ? undefined : {
          setup: () => open('goal'),
          card: face => {
            const found = locate(draft, snap.view, face.uid)
            if (!busy && found) openZone(found.zone, found.index)
          },
          zone: (name, server) => openZone(server ? name + '.' + server : name),
          newServer: (draft.servers?.length ?? 0) >= puzzleServerLimit ? undefined : () => openZone('root.' + nextRemote(draft)),
        },
        finished: <div className="pbFinish">
          <strong>{board?.error ? translate(board.error) : status}</strong>
          <div className="pbFlow">
            {verified && <button className="pbPrimary" onClick={share}>{t('Publish puzzle')}</button>}
            <button onClick={() => open('solution')}>{t('Review moves')}</button>
            <button onClick={() => toEditor()}>{t('Edit position')}</button>
          </div>
        </div>,
      }} /> : <div className="pbLoading">{busy ? t('Loading…') : <button onClick={() => show()}>{t('Retry')}</button>}</div>}
    {dialog && <Modal wide={dialog === 'zones'} label={title} close={close}>
      <h2 className="pbDialogHeading">{title}</h2>
      {dialog === 'zones' ? <Zones puzzle={draft} change={change} close={close} zone={zone} setZone={setZone} slot={slot} setSlot={setSlot} />
        : dialog === 'goal' ? <Goal puzzle={draft} change={change} />
        : dialog === 'notes' ? <Notes puzzle={draft} change={change} /> : solution}
      {!pending && dialog !== 'solution' &&
        <div className="pbDone"><button onClick={close} className="pbPrimary">{t('Done')}</button></div>}
    </Modal>}
  </div>
}
