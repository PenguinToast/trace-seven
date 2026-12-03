import { useState, useEffect, useRef } from 'react'
import { createPortal } from 'react-dom'
import { boardCommand, rpc } from '../client.ts'
import { chatReadKey } from '../chatRead.ts'
import { rewindBlock, type RewindNotice as Receipt, type Snapshot } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Modal } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { tab } from '../storage.ts'
import { Conversation } from './Conversation.tsx'
import { RewindControls } from './rewind.tsx'
import './tableTalk.css'

function RewindReceipt({ receipt, side }: { receipt: Receipt; side: Side }) {
  const { by, count, turn } = receipt
  const who = by === side ? 'You' : by === 'corp' ? 'Corp' : 'Runner'
  return (
    <span className={'rewindReceipt ' + by}>
      <Glyph name="undo" />
      <strong>{who} rewound {count} {count === 1 ? 'decision' : 'decisions'}</strong>
      <span>{turn ? 'Turn ' + turn : 'Setup'}</span>
    </span>
  )
}

// A rewind can replace the whole result screen or arrive over an open
// dialog. Keep this above both, without taking focus or intercepting taps.
export function RewindNotice({ snap }: { snap: Snapshot }) {
  const { brief: b, lastRewind: receipt } = snap
  const key = 'rewind.' + b.id + '.' + b.side
  const [seen, mark] = useState(() => Number(tab.get(key) ?? b.branch))
  const banner = useRef<HTMLDivElement>(null)
  const show = receipt && receipt.branch === b.branch && b.branch > seen
  useEffect(() => {
    tab.set(key, String(seen))
    if (!show) return
    const el = banner.current!
    let timer: number
    function display() {
      clearTimeout(timer)
      if (document.hidden) return
      if (!el.matches(':popover-open')) el.showPopover()
      timer = window.setTimeout(() => mark(b.branch), 4500)
    }
    display()
    document.addEventListener('visibilitychange', display)
    return () => {
      clearTimeout(timer)
      document.removeEventListener('visibilitychange', display)
    }
  }, [key, seen, show, b.branch])
  return show && (
    <div key={b.branch} ref={banner} popover="manual" role="status" className="rewindNotice">
      <RewindReceipt receipt={receipt} side={b.side} />
    </div>
  )
}

// One place to agree on a correction, even while the table is paused.
// Every label comes from this player's own historical perspective.
export function TableTalk({ snap, offline, opponentOnline }: {
  snap: Snapshot
  offline?: boolean
  opponentOnline?: boolean
}) {
  const { brief: b, chat, rewind: r } = snap
  const blocked = rewindBlock(b)
  const [page, open] = useState<'chat' | 'history' | ''>('')
  const [draft, edit] = useState('')
  const readKey = chatReadKey(b.id, b.side)
  const [read, seen] = useState(() => b.room ? Number(tab.get(readKey)) : 0)
  const [error, report] = useState('')
  const [sending, send] = useState(false)
  const [notice, setNotice] = useState('')
  const prev = useRef(snap)
  const historyRevision = useRef(b.revision)
  const input = useRef<HTMLInputElement>(null)
  const proposal = r?.proposal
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
    } else if (was.brief.branch !== b.branch) {
      // Keep a conversation and its draft open during an instant rewind.
      if (was.rewind || page !== 'chat') close()
      setNotice(snap.lastRewind ? '' : 'Rewound · Check Timing before replaying')
    } else if (was.rewind) {
      close()
      setNotice('Rewind declined or cancelled')
    }
  }, [proposal, b.branch])
  useEffect(() => {
    if (!notice) return
    const t = setTimeout(() => setNotice(''), 4200)
    return () => clearTimeout(t)
  }, [notice])
  useEffect(() => {
    if (read) tab.set(readKey, String(read))
  }, [readKey, read])
  useEffect(() => {
    if (page === 'chat' && !r && matchMedia('(hover: hover)').matches) input.current?.focus()
  }, [page])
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
      {!r && b.room && !b.rematched && (
        <button
          aria-haspopup="dialog"
          className={'chatButton' + (unread.length ? ' incoming' : '')}
          aria-label="Chat"
          aria-description={unread.length ? unread.length + ' unread' : undefined}
          title={unread.at(-1)?.text}
          onClick={() => open('chat')}
        >
          <Glyph name="chat" /> Chat
          {!!unread.length && <b className="unreadBadge" aria-live="polite">{unread.length}</b>}
        </button>
      )}
      {r ? (
        <button aria-haspopup="dialog" className="incoming tableNote" onClick={() => open('chat')}>
          {b.winner ? 'Review rewind' : 'Paused · Review rewind'}
        </button>
      ) : notice && (
        <small role="status" className="tableNote">
          {notice}
        </small>
      )}
      {page &&
        createPortal(
          <Modal close={close} label={title}>
            <div className={'talk ' + b.side}>
              <h2>{title}</h2>
              {!r && snap.lastRewind && <div className="lastRewind" role="status">
                <RewindReceipt receipt={snap.lastRewind} side={b.side} />
              </div>}
              {(page === 'history' || r) && (blocked ? <p role="status">{blocked}</p> : (
                <RewindControls
                  key={[b.id, b.branch, b.revision, proposal].join('/')}
                  brief={b}
                  request={r}
                  updated={historyRevision.current !== b.revision}
                  disabled={disabled}
                  answer={answer}
                  rewind={(to) => submit(() => boardCommand(b, 'rewind', { to }))}
                />
              ))}
              {page === 'chat' && (
                <>
                  <Conversation snap={snap} offline={offline} opponentOnline={opponentOnline}
                    unread={unread.length} read={seen} />
                  <form
                    onSubmit={(e) => {
                      e.preventDefault()
                      if (!draft.trim() || disabled || b.rematched) return
                      submit(async () => {
                        await rpc('chat', { match: b.id, text: draft.trim() })
                        edit((current) => (current === draft ? '' : current))
                      })
                    }}
                  >
                    <input
                      ref={input}
                      autoComplete="off"
                      enterKeyHint="send"
                      maxLength={500}
                      aria-label="Table message"
                      placeholder={'Message the ' + opponent}
                      value={draft}
                      onChange={(e) => edit(e.currentTarget.value)}
                    />
                    <button disabled={!draft.trim() || disabled || b.rematched}>Send</button>
                  </form>
                  {!r && (
                    <div className="chatFoot">
                      <span>{b.rematched ? 'Chat closed for the rematch.' : 'The last 64 messages stay through rewinds.'}</span>
                      {!blocked && b.revision > 0 && (
                        <button className="bare" disabled={disabled} onClick={openHistory}>Rewind…</button>
                      )}
                    </div>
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
