import { useState, useEffect, useRef } from 'react'
import { rpc } from '../client.ts'
import type { Snapshot, HistoryPoint } from '../../protocol.ts'
import { Modal, text } from '../shared.tsx'

function mark(p: HistoryPoint) {
  return (
    (p.turn ? 'Turn ' + p.turn : 'Setup') +
    ' · ' +
    p.side +
    ' · ' +
    p.phase.replaceAll('-', ' ') +
    ' · #' +
    p.rev
  )
}
const warning =
  'Rewind undoes this decision, later moves and timing changes. Players still know what they saw.'

// One place to agree on a correction, even while the table is paused.
// Every label comes from this player's own historical perspective.
export function TableTalk({ snap, offline }: { snap: Snapshot; offline?: boolean }) {
  const { brief: b, chat, rewind: r } = snap
  const [page, open] = useState<'chat' | 'history' | ''>('')
  const [lines, list] = useState<HistoryPoint[]>()
  const [point, pick] = useState<HistoryPoint>()
  const [draft, edit] = useState('')
  const [read, seen] = useState(0)
  const [error, report] = useState('')
  const [sending, send] = useState(false)
  const [notice, setNotice] = useState('')
  const prev = useRef(snap)
  const log = useRef<HTMLDivElement>(null)
  const proposal = r?.proposal
  const last = chat?.at(-1)?.n || 0
  const unread = chat?.filter((m) => m.n > read && m.side !== b.side) || []
  const close = () => {
    open('')
    report('')
    pick(undefined)
  }
  const vote = (op: string, body: object) =>
    rpc(op, { match: b.id, revision: b.revision, branch: b.branch, ...body })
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
  useEffect(() => {
    if (page !== 'history') {
      list(undefined)
      return
    }
    let active = true
    rpc<{ history: HistoryPoint[] }>('history', { match: b.id })
      .then((data) => {
        if (active) list(data.history.reverse())
      })
      .catch((e) => {
        if (active) report(e.message)
      })
    return () => {
      active = false
    }
  }, [page, b.branch, b.id, b.revision])
  const disabled = offline || sending
  const answer = (agree: boolean) => submit(() => vote('answer', { proposal, agree }))
  const own = r?.by === b.side
  return (
    <>
      {!r && (
        <button disabled={!b.revision || offline} onClick={() => open('history')}>
          Rewind
        </button>
      )}
      {b.room && (
        <button className={unread.length ? 'incoming' : ''} onClick={() => open('chat')}>
          Chat{unread.length ? ' · ' + unread.length : ''}
        </button>
      )}
      {r ? (
        <button className="incoming tableNote" onClick={() => open('chat')}>
          Paused · Review rewind
        </button>
      ) : notice ? (
        <small role="status" className="tableNote">
          {notice}
        </small>
      ) : (
        unread.length > 0 && (
          <button className="tableNote latestLine" aria-live="polite" onClick={() => open('chat')}>
            {unread.at(-1)!.text}
          </button>
        )
      )}
      {page && (
        <Modal close={close}>
          <div className="talk">
            {page === 'history' ? (
              <>
                <h2>Replay a decision</h2>
                <small>Newest first{b.room && ' · Both players must agree'}</small>
                <div className="historyList">
                  {lines?.map((p) => (
                    <button key={p.rev} aria-pressed={point?.rev === p.rev} onClick={() => pick(p)}>
                      <small>{mark(p)}</small>
                      <span>{text(p.label)}</span>
                    </button>
                  ))}
                  {!lines && !error && 'Loading decisions…'}
                  {lines?.length === 0 && 'No earlier decisions.'}
                </div>
                {point && <p>{warning}</p>}
                <button
                  className="primary"
                  disabled={!point || disabled}
                  onClick={() => submit(() => vote('rewind', { to: point!.rev }))}
                >
                  {b.room ? 'Request rewind' : 'Rewind here'}
                  {point ? ' · #' + point.rev : ''}
                </button>
              </>
            ) : (
              <>
                <h2>{r ? 'Rewind requested' : 'Table chat'}</h2>
                {r && (
                  <div className="proposal">
                    <small>{mark(r.point)}</small>
                    <h3>{text(r.point.label)}</h3>
                    {r.context && <p>{r.context}</p>}
                    <p>{warning}</p>
                    {own ? (
                      <div>
                        <p>Play is paused until your opponent replies or you cancel.</p>
                        <button disabled={disabled} onClick={() => answer(false)}>
                          Cancel request
                        </button>
                      </div>
                    ) : (
                      <div className="row">
                        <button disabled={disabled} onClick={() => answer(false)}>
                          Decline
                        </button>
                        <button disabled={disabled} className="primary" onClick={() => answer(true)}>
                          Accept rewind
                        </button>
                      </div>
                    )}
                  </div>
                )}
                <small>Private chat · Last 64 messages kept through rewinds</small>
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
                    placeholder="Message the other player"
                    value={draft}
                    onChange={(e) => edit(e.currentTarget.value)}
                  />
                  <button disabled={!draft.trim() || disabled}>Send</button>
                </form>
                {!r && b.revision > 0 && (
                  <button className="bare" onClick={() => open('history')}>
                    Rewind…
                  </button>
                )}
              </>
            )}
            {error && <p role="alert">{error}</p>}
          </div>
        </Modal>
      )}
    </>
  )
}
