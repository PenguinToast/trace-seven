import { display } from '../i18n/slots.ts'
import { visibleLimit } from '../disabled.ts'
import { authorMove } from '../../liveMove.ts'
import { moveMessage } from '../../engine/playbackMove.ts'
import { stableJSON } from '../../stableJSON.ts'
import { actionRepliesOnly, hasRecording } from '../../puzzles/author.ts'
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Replies, type ReplyForm } from './Replies.tsx'
import { locate, nextRemote, setupZones } from '../../puzzles/editorZones.ts'
import { puzzleListing } from '../../puzzles/listing.ts'
import { puzzleGoalMessage, puzzleIntelRow } from '../../puzzles/messages.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { logWindow } from '../../logEvents.ts'
import { puzzleServerLimit, type PublishedPuzzle, type Puzzle } from '../../puzzles/types.ts'
import { puzzleDuration } from '../puzzleLibrary.ts'
import { rival, type Snapshot } from '../../protocol.ts'
import type { MovePlan } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Icon, Modal } from '../shared.tsx'
import { Table } from '../table/Table.tsx'
import { Goal, Notes } from './Settings.tsx'
import { Solution, type Inspect } from './Solution.tsx'
import { Zones } from './Zones.tsx'
import { useRecorder, type RecorderProps } from './useRecorder.ts'
import './editor.css'

type Props = RecorderProps & {
  back: () => void
  publish: (draft: PublishedPuzzle) => void
  status?: ReactNode
}

function listing(p: Puzzle) {
  // Moving a card can temporarily invalidate a previously chosen intel range.
  try { return puzzleListing(p) }
  catch { return puzzleListing({ ...p, intel: [] }) }
}

type Dialog = 'zones' | 'goal' | 'notes' | 'solution' | 'capture' | 'reply' | ''

export function Editor(props: Props) {
  const { draft, back, publish } = props
  const { t, translate, diagnostic } = useLanguage()
  const rec = useRecorder(props)
  const { lines, index, verified, capture, setCapture, board, mode, cursor, branch, busy, review, history, error, fail, edit, play, show, finishEdits } = rec
  const [dialog, open] = useState<Dialog>('')
  const [zone, setZone] = useState('rig')
  const [slot, setSlot] = useState<number | null>(null)
  const [revealed, reveal] = useState(0)
  const [flipped, flip] = useState(false)
  const editing = mode === 'edit', recording = mode === 'record'
  const [reply, setReply] = useState<ReplyForm>({})
  const offer = recording && board?.offer
  const actionsOnly = !!offer && actionRepliesOnly(draft)
  const picked = offer && (reply.picked ?? offer.selected)
  const payment = offer && board.view.funding && (reply.extra && reply.extra.key === picked
    ? reply.extra.move : offer.options.find(o => o.key === picked)?.move)
  const recordedPayment = payment && payment.kind === 'pay' && payment.remaining
    ? [payment.credits, ...payment.remaining.map(source => source.credits)] : undefined
  const inspectNext = useRef<Inspect | undefined>(undefined)
  useEffect(() => {
    const intent = inspectNext.current
    inspectNext.current = undefined
    setReply(intent === 'branch' ? { branch: true } : {})
    if (offer && intent !== 'board') open('reply')
  }, [board])
  const seat = offer ? rival(draft.side) : editing && flipped ? rival(draft.side) : draft.side
  const solver = t(draft.side === 'corp' ? 'Corp' : 'Runner')
  const viewLabel = t('{0} view', { 0: solver })
  const noteLabel = t('Intel &') + ' ' + t('Hints')
  const position = useMemo(() => listing(draft), [draft])
  const length = lines[index].moves.length
  const started = hasRecording(lines[index])
  const validated = review?.validCount ?? 0
  const issue = review?.error
  const status = review?.verified ? t(lines[index].defense ? 'Replies verified' : 'Solution verified') : issue ? t('Needs edits') :
    started ? t('In progress') : t('Record solution')
  const missed = board?.error?.key === 'Goal missed'
  const scripted = (lines[index].decisions ?? lines[index].replies)?.some(rule => rule.move)
  const actionLabel = review?.verified || issue ? t('Review moves') : started ? t('Resume recording') : t('Record solution')
  const pending = dialog === 'zones' && !setupZones(draft).includes(zone)
  const title = pending ? t('Create Server {n}', { n: display(zone.split('.remote')[1]) })
    : dialog === 'capture' ? t('Opponent replies') : dialog === 'reply' ? t(reply.branch ? 'New line' : offer && offer.step.rule !== undefined ? 'Edit reply' : 'Record reply')
    : dialog === 'zones' ? t('Cards & zones') : dialog === 'notes' ? noteLabel
    : dialog === 'goal' ? t('Goal & setup') : t('Solution')

  function close() {
    open('')
    finishEdits()
  }
  function cancelBranch() {
    setReply({})
    open('solution')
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
  async function command(key: string, plan?: MovePlan) {
    if (key === 'undo') return seek(Math.max(0, cursor - 1))
    if (key === 'reset-puzzle') return seek(0)
    if (!board) return
    if (offer) {
      const planned = plan && Object.keys(plan).length > 0
      const option = !planned && offer.options.find(o => o.key === key)
      function choose(extra?: ReplyForm['extra']) {
        const match = extra ?? option
        setReply(match ? { ...reply, picked: match.key, extra, bundled: false } : { ...reply, bundled: true })
        open('reply')
      }
      // Legacy click-based replies cannot store a plan or a timing change.
      if (option || actionsOnly) return choose()
      return rec.previewReply(authorMove(board.view, key, plan), preview => {
        if (!preview) return choose()
        const { move, caption } = preview
        choose({ key: stableJSON(move), move, caption: caption ?? moveMessage(move) })
      })
    }
    return play(cursor, authorMove(board.view, key, plan))
  }
  function share() {
    if (!verified || busy) return
    open('')
    publish(draft)
  }
  function download() {
    if (busy) return
    const blob = new Blob([JSON.stringify(draft, null, 2)], { type: 'application/json' })
    const link = document.createElement('a')
    link.download = draft.id + '.json'
    link.href = URL.createObjectURL(blob)
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 2000)
  }
  const action = review?.verified || issue ? () => open('solution') : () => seek(length)
  const header = <header className="pbNav">
    <button className="pbTitle" disabled={busy} onClick={back} aria-label={t('My puzzles')}>
      <Icon name="back" /><span><small>{t('Puzzle builder')}</small>
        <strong dir="auto">{draft.title || t('Untitled puzzle')}</strong>
      </span>
    </button>
    {props.status}
    <div className="pbNavActions">
      {editing && <button aria-label={t('Undo edit')} title={t('Undo edit')} disabled={visibleLimit(!history.length, 'position') || busy}
        onClick={() => change(history.at(-1)!, true)}><Icon name="undo" /></button>}
      {editing
        ? <button disabled={busy} onClick={() => show(draft, 'preview')} aria-label={viewLabel} title={viewLabel}>
            <Icon name="watch" /><span className="pbWide">{viewLabel}</span>
          </button>
        : <button disabled={busy} onClick={() => toEditor()} aria-label={t('Edit position')} title={t('Edit position')}>
            <Icon name="edit" /><span className="pbWide">{t('Edit position')}</span>
          </button>}
      {recording && !board?.view.winner && <button className={'pbOpponent' + (offer || capture ? ' choosing' : '')}
        disabled={busy} onClick={() => open(offer ? 'reply' : 'capture')} aria-label={t('Opponent replies')}>
        <Icon name="swap" /><span className="pbWide">{t('Opponent replies')} ·</span>
        <span>{offer ? t('Edit reply') : capture ? t('You choose') : t('Architect')}</span>
      </button>}
      {recording
        ? <button className={board?.verified ? 'pbVerified' : 'pbActive'} disabled={busy} onClick={() => open('solution')} aria-label={t('Review moves')}>
            {board?.verified ? <Icon name="check" /> : <i className="pbDot" />}
            <span className="pbWide">{lines.length > 1 ? t('Line {n}', { n: index + 1 }) + ' ·' : t('Moves')}</span>
            {cursor < length ? cursor + '/' + length : cursor}<Icon name="log" />
          </button>
        : <button className="pbPrimary" disabled={busy} onClick={action} aria-label={actionLabel}>
            {verified ? <Icon name="check" /> : issue ? <Icon name="interrupt" /> : <i className="pbDot" />}
            <span className="pbWide">{actionLabel}</span>
            <span className="pbNarrow">{t(review?.verified || issue ? 'Review' : started ? 'Continue' : 'Record')}</span>
          </button>}
      {recording && cursor < validated &&
        <button disabled={busy} aria-label={t('Next move')} onClick={() => seek(cursor + 1)}><Icon name="chevron" /></button>}
    </div>
  </header>

  const panel = <aside className="desk pbDesk">
    <div className="pbBlock">
      <button className="pbGoal" disabled={visibleLimit(!editing, 'status')} onClick={() => open('goal')} aria-label={editing ? t('Goal & setup') : undefined}>
        <span className="pbCap"><Icon name="target" />{solver} · {t('Goal')}{editing && <Icon name="edit" />}</span>
        <strong>{translate(puzzleGoalMessage(draft))}</strong>
        <small>{puzzleDuration(draft, t)} · {t('Clicks')} {draft.clicks}</small>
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

  const solution = dialog === 'solution' && <Solution rec={rec} draft={rec.working}
    close={close} edit={toEditor} share={share} download={download}
    inspect={(step, index, intent) => {
      open('')
      inspectNext.current = intent
      void play(step.after, undefined, { index, stop: step.stop })
    }} />

  const chooser = dialog === 'capture' && <div className="pbReply">
    <p>{t('Pause for opponent choices. Architect handles the rest.')}</p>
    <div className="pbFlow">
      <button className="pbPrimary" onClick={() => { setCapture(true); close() }}>{t('Record opponent replies')}</button>
      <button onClick={() => { setCapture(false); close() }}>{t('Let Architect choose')}</button>
    </div>
    <p>{t('Recorded replies still apply.')}</p>
  </div>

  const snap: Snapshot | undefined = board && {
    brief: { id: draft.id, title: draft.title, at: 0, side: recording ? seat : draft.side, revision: cursor, branch,
      shared: false, share: false, rematch: false, level: 2, puzzle: draft.id, winner: board.view.winner },
    view: editing ? { ...board.view, side: seat } : board.view,
    decklist: puzzleDecks(draft)[seat].cards, undo: cursor > 0, perspective: editing ? 'omni' : undefined,
  }
  return <div className={'screen tablePage pbApp ' + mode}>
    {header}
    {error && <div role="alert" className="pbError"><span>{diagnostic(error)}</span>
      <button aria-label={t('Close')} onClick={() => fail(undefined)}><Icon name="close" /></button>
    </div>}
    {snap ? <Table key={mode + seat + branch} snap={snap} result={null} command={recording ? command : undefined} waiting={busy}
      puzzle={{ position, library: back, review: () => open('solution'), statsButton: null, hintsButton: null,
        revealed, reveal, complete: false }}
      editor={{
        log: board?.log ?? logWindow(snap.view),
        recordedPayment, actionsOnly,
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
          {missed && !scripted ? <span>{t('To keep this line, record an opponent reply in Review moves.')}</span>
            : !verified && (lines.length > 1 || lines[index].defense) &&
              <span>{t('To publish, verify every line and include at least one win.')}</span>}
          <div className="pbFlow">
            {missed && scripted && <button disabled={busy} onClick={() => {
              open('solution')
              void rec.setDefense(index, true)
            }}>{t('Keep opponent replies')}</button>}
            {verified && <button className="pbPrimary" onClick={share}>{t('Publish puzzle')}</button>}
            <button onClick={() => open('solution')}>{t('Review moves')}</button>
            <button onClick={() => toEditor()}>{t('Edit position')}</button>
          </div>
        </div>,
      }} /> : <div className="pbLoading">{busy ? t('Loading…') : <button onClick={() => show()}>{t('Retry')}</button>}</div>}
    {dialog && <Modal wide={dialog === 'zones' || dialog === 'solution' && lines.some(l => l.moves.length)}
      label={title} close={dialog === 'reply' && reply.branch ? cancelBranch : close}>
      {dialog !== 'solution' && <h2 className="pbDialogHeading">{title}</h2>}
      {dialog === 'zones' ? <Zones puzzle={draft} change={change} close={close} zone={zone} setZone={setZone} slot={slot} setSlot={setSlot} />
        : dialog === 'goal' ? <Goal puzzle={draft} change={change} />
        : dialog === 'notes' ? <Notes puzzle={draft} change={change} /> : dialog === 'capture' ? chooser
        : dialog === 'reply' && offer ? <Replies rec={rec} draft={rec.working} form={reply} set={setReply} close={close}
            cancel={cancelBranch} /> : solution}
      {!pending && ['zones', 'goal', 'notes'].includes(dialog) &&
        <div className="pbDone"><button onClick={close} className="pbPrimary">{t('Done')}</button></div>}
    </Modal>}
  </div>
}
