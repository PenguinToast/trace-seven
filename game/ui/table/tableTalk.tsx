import { useState, useEffect, useRef } from 'react'
import { createPortal } from 'react-dom'
import { boardCommand, rpc } from '../client.ts'
import { rewindBlock, type Snapshot } from '../../protocol.ts'
import { Modal } from '../shared.tsx'
import { RewindControls } from './rewind.tsx'
import './tableTalk.css'

// One place to agree on a correction, even while the table is paused.
// Every label comes from this player's own historical perspective.
export function TableTalk({ snap, offline }: { snap: Snapshot; offline?: boolean }) {
  const { brief: b, chat, rewind: r } = snap
  const blocked = rewindBlock(b)
  const [page, open] = useState<'chat' | 'history' | ''>('')
  const [draft, edit] = useState('')
  const [read, seen] = useState(0)
  const [error, report] = useState('')
  const [sending, send] = useState(false)
  const [notice, setNotice] = useState('')
  const prev = useRef(snap)
  const historyRevision = useRef(b.revision)
  const log = useRef<HTMLDivElement>(null)
  const proposal = r?.proposal
  const last = chat?.at(-1)?.n || 0
  const unread = chat?.filter((m) => m.n > read && m.side !== b.side) || []
  const close = () => {
    open('')
    report('')
  }
  const openHistory = () => {
    historyRevision.current = b.revision
    report('')
    open('history')
  }
  async function submit(work: () => Promise<unknown>) {
    if (sending) return
    report('')
    send(true)
    try {
      await work()
    } catch (e) {
      report((e as Error).message)
    } finally {
      send(false)
    }
  }
  useEffect(() => {
    const was = prev.current
    prev.current = snap
    if (r) {
      open('chat')
      report('')
      setNotice('')
    } else if (was.brief.branch !== b.branch || was.rewind) {
      close()
      setNotice(
        was.brief.branch !== b.branch
          ? 'Rewound · Check Timing before replaying'
          : 'Rewind declined or cancelled',
      )
    }
  }, [proposal, b.branch])
  useEffect(() => {
    if (!notice) return
    const t = setTimeout(() => setNotice(''), 4200)
    return () => clearTimeout(t)
  }, [notice])
  useEffect(() => {
    if (page === 'chat') {
      seen(last)
      if (log.current) log.current.scrollTop = log.current.scrollHeight
    }
  }, [page, last])
  const disabled = offline || sending
  const answer = (agree: boolean) => submit(() => boardCommand(b, 'answer', { proposal, agree }))
  const opponent = b.side === 'corp' ? 'Runner' : 'Corp'
  const title = r
    ? r.by === b.side
      ? 'Rewind requested'
      : opponent + ' requests a rewind'
    : page === 'history'
    ? 'Rewind match'
    : 'Table chat'
  return (
    <>
      {!r && !blocked && (
        <button aria-haspopup="dialog" disabled={!b.revision || offline} onClick={openHistory}>
          Rewind
        </button>
      )}
      {!b.winner && b.room && (
        <button
          aria-haspopup="dialog"
          className={unread.length ? 'incoming' : ''}
          onClick={() => open('chat')}
        >
          Chat{unread.length ? ' · ' + unread.length : ''}
        </button>
      )}
      {r ? (
        <button aria-haspopup="dialog" className="incoming tableNote" onClick={() => open('chat')}>
          {b.winner ? 'Review rewind' : 'Paused · Review rewind'}
        </button>
      ) : notice ? (
        <small role="status" className="tableNote">
          {notice}
        </small>
      ) : (
        !b.winner && unread.length > 0 && (
          <button className="tableNote latestLine" aria-live="polite" onClick={() => open('chat')}>
            {unread.at(-1)!.text}
          </button>
        )
      )}
      {page &&
        createPortal(
          <Modal close={close} label={title}>
            <div className={'talk ' + b.side}>
              <h2>{title}</h2>
              {blocked ? <p role="status">{blocked}</p> : (page === 'history' || r) && (
                <RewindControls
                  key={[b.id, b.branch, b.revision, proposal].join('/')}
                  brief={b}
                  request={r}
                  updated={historyRevision.current !== b.revision}
                  disabled={disabled}
                  answer={answer}
                  rewind={(to) => submit(() => boardCommand(b, 'rewind', { to }))}
                />
              )}
              {page === 'chat' && (
                <>
                  {!r && <small>Private chat · Last 64 messages kept through rewinds</small>}
                  <div className="chatLines" role="log" aria-label="Table messages" ref={log}>
                    {chat?.map((m) => (
                      <div key={m.n} className={m.side}>
                        <small>{m.side === b.side ? 'You' : m.side}</small> {m.text}
                      </div>
                    ))}
                  </div>
                  <form
                    onSubmit={(e) => {
                      e.preventDefault()
                      if (!draft.trim()) return
                      submit(async () => {
                        await rpc('chat', { match: b.id, text: draft.trim() })
                        edit((current) => (current === draft ? '' : current))
                      })
                    }}
                  >
                    <input
                      maxLength={500}
                      aria-label="Table message"
                      placeholder={'Message the ' + opponent}
                      value={draft}
                      onChange={(e) => edit(e.currentTarget.value)}
                    />
                    <button disabled={!draft.trim() || disabled}>Send</button>
                  </form>
                  {!r && b.revision > 0 && (
                    <button className="bare" disabled={disabled} onClick={openHistory}>
                      Rewind…
                    </button>
                  )}
                </>
              )}
              {error && <p role="alert">{error}</p>}
            </div>
          </Modal>,
          document.body,
        )}
    </>
  )
}
