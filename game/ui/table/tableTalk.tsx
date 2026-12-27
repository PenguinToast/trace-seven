import { catalogKey } from '../i18n/messages.ts'
import { pending, visibleLimit } from '../disabled.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Fragment, useState, useEffect, useId, useLayoutEffect, useRef } from 'react'
import { createPortal } from 'react-dom'
import { boardCommand, rpc } from '../client.ts'
import { chatReadKey } from '../chatRead.ts'
import { useFieldOpener } from '../device.ts'
import { matchErrors, rewindBlock, type ChatLine, type RewindNotice as Receipt, type Snapshot } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Modal } from '../shared.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { tab, useStored } from '../storage.ts'
import { obscured, watchVisibility } from '../visibility.ts'
import { ChatByline, Conversation } from './Conversation.tsx'
import { RewindControls, RewindTool } from './rewind.tsx'
import { ChatSplit } from './ChatSplit.tsx'
import './tableTalk.css'

function RewindReceipt({ receipt, side }: { receipt: Receipt; side: Side }) {
  const { translate } = useLanguage()
  const { by, count, turn } = receipt
  const who = msg(by === side ? 'You' : by === 'corp' ? 'Corp' : 'Runner')
  return (
    <span className={'rewindReceipt ' + by}>
      <Glyph name="undo" />
      <strong>{translate(msg(count === 1 ? '{0} rewound {1} decision' : '{0} rewound {1} decisions', who, count))}</strong>
      <span>{translate(turn ? msg('Turn {0}', turn) : msg('Setup'))}</span>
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

// Let a player finish their move without opening chat or losing their place
// in the conversation. Only ChatLog advances the read marker.
function ChatPreview({ recent, shared, inline, dismiss, reply }: {
  recent: ChatLine[]
  shared: boolean
  inline: boolean
  dismiss: (n: number) => void
  reply: (focus: boolean) => void
}) {
  const { t } = useLanguage()
  const replyButton = useFieldOpener(reply)
  const [held, hold] = useState(false)
  const preview = useRef<HTMLDivElement>(null)
  const last = recent.at(-1)!
  const n = last.n
  useEffect(() => {
    if (held) return
    let timer: number | undefined
    const update = () => {
      if (obscured(preview.current)) {
        clearTimeout(timer)
        timer = undefined
      } else {
        timer ??= window.setTimeout(() => dismiss(n), 9000)
      }
    }
    update()
    const stop = watchVisibility(update)
    return () => {
      clearTimeout(timer)
      stop()
    }
  }, [n, held, dismiss])
  return (
    <div className={'chatPreview ' + (last.side ?? 'audience')} ref={preview}
      onFocus={() => hold(true)} onBlur={() => hold(false)}>
      <div role="status">
        {recent.map((m, i) => <Fragment key={m.n}>
          {(!i || m.name !== recent[i - 1].name || m.side !== recent[i - 1].side) && (
            <ChatByline line={m} audience={i ? undefined : shared ? 'Everyone' : 'Players only'} />
          )}
          <p dir="auto">{m.text}</p>
        </Fragment>)}
      </div>
      <button aria-haspopup={inline ? undefined : 'dialog'} {...replyButton}>{t('Reply')}</button>
      <button className="bare" aria-label={t('Dismiss message preview')} onClick={() => dismiss(n)}>
        <Icon name="close" />
      </button>
    </div>
  )
}

// Wide desks can keep the match log in view even in solo play. Touch
// layouts and split screens need the space for choices and the keyboard.
export function useChatDock() {
  const [layout, setLayout] = useState<'compact' | 'portrait' | 'inline' | 'log' | 'chat'>('compact')
  const [dock, attach] = useState<HTMLDivElement | null>(null)
  useLayoutEffect(() => {
    const compact = matchMedia('(max-width: 1080px), (max-height: 559px), (orientation: portrait), (horizontal-viewport-segments: 2), (vertical-viewport-segments: 2)')
    // Smaller phones only have the log dialog. Skip building an
    // invisible second history on each move. CSS fits it on larger mats.
    const inline = matchMedia('(min-width: 680px) and (min-height: 651px), (min-height: 560px) and (aspect-ratio > 5/4), (horizontal-viewport-segments: 2), (vertical-viewport-segments: 2)')
    const hover = matchMedia('(hover: hover)')
    const portrait = matchMedia('(aspect-ratio < 1/1)')
    const update = () => setLayout(!compact.matches ? hover.matches ? 'chat' : 'log'
      : inline.matches ? 'inline' : portrait.matches ? 'portrait' : 'compact')
    update()
    const queries = [compact, inline, hover, portrait]
    for (const query of queries) query.addEventListener('change', update)
    return () => { for (const query of queries) query.removeEventListener('change', update) }
  }, [])
  return { layout: layout === 'portrait' ? 'compact' : layout, portrait: layout === 'portrait', attach, dock }
}

// Spectators can flip the board or change perspective without losing a
// draft or seeing old messages as new. Only seats carry reads from the room.
export function useTableChat({ brief: b, chat, spectator, allowSpectatorChat }: Snapshot) {
  const readKey = !spectator && b.room ? chatReadKey(b.id, b.side) : undefined
  const [read, seen] = useState(() => readKey ? Number(tab.get(readKey)) : chat?.at(-1)?.n ?? 0)
  const [through, dismiss] = useState(0)
  const [draft, edit] = useState('')
  const [page, open] = useState<'chat' | 'history' | ''>('')
  const unread = chat?.filter(m => m.n > read && !m.mine) ?? []
  useEffect(() => {
    if (readKey && read) tab.set(readKey, String(read))
  }, [readKey, read])
  useEffect(() => { edit('') }, [allowSpectatorChat])
  return { page, open, draft, edit, seen, unread, dismiss, recent: unread.slice(-2).filter(m => m.n > through) }
}

type TalkProps = {
  snap: Snapshot
  undo?: { busy: boolean; perform: () => void }
  dock?: HTMLDivElement | null
  offline?: boolean
  opponentOnline?: boolean
}

export function TableTalk(props: TalkProps) {
  const chat = useTableChat(props.snap)
  return <TableTalkControls {...props} chat={chat} />
}

// Seats can agree on a correction in the same conversation while paused.
export function TableTalkControls({ snap, dock, offline, opponentOnline, chat, undo }: TalkProps & {
  chat: ReturnType<typeof useTableChat>
}) {
  const { t, translate } = useLanguage()
  const { brief: b, rewind: r, spectator } = snap
  const { page, open, draft, edit, seen, unread, recent, dismiss } = chat
  const blocked = rewindBlock(b)
  const canRewind = !spectator && !b.archivedRoom && !blocked
  const canChat = !r && !b.archivedRoom && !b.rematched && (spectator ? snap.allowSpectatorChat : b.room)
  // The desktop preference must never open a dialog on a compact layout.
  // Only an explicit conversation follows the player between layouts.
  const [dockOpen, setDockOpen] = useStored('tableChatOpen', true)
  const panel = dock && !r && (page === 'chat' || (!page && dockOpen))
  const id = useId()
  const [error, report] = useState('')
  const [sending, send] = useState(false)
  const [notice, setNotice] = useState('')
  const guided = b.lesson && !snap.independent
  const prev = useRef(snap)
  const [historyStart, setHistoryStart] = useState({ branch: b.branch, revision: b.revision })
  // A rewind changes branch before the close effect runs. Don't mount a new
  // picker and request a history that would immediately be discarded.
  const picking = page === 'history' && historyStart.branch === b.branch
  const input = useRef<HTMLInputElement>(null)
  const focusChat = useRef(false)
  const chatButton = useRef<HTMLButtonElement>(null)
  const proposal = r?.proposal
  const close = () => {
    open('')
    report('')
  }
  const showChat = (focus: boolean) => {
    if (dock) setDockOpen(true)
    focusChat.current = focus
    open('chat')
  }
  const openChat = useFieldOpener(showChat)
  const collapseChat = () => {
    setDockOpen(false)
    close()
    chatButton.current?.focus({ preventScroll: true })
  }
  const openHistory = () => {
    setHistoryStart({ branch: b.branch, revision: b.revision })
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
    } else if (!spectator && was.brief.branch !== b.branch) {
      // Keep a conversation and its draft open during an instant rewind.
      if (was.rewind || page !== 'chat') close()
      setNotice(snap.lastRewind ? '' : guided ? 'Rewound' : 'Rewound · Check Timing before replaying')
    } else if (was.rewind) {
      if (blocked === matchErrors.reopenExpired) {
        // Leave the explanation in an open dialog, without any stale vote.
        if (page) openHistory()
        else setNotice(blocked)
      } else {
        close()
        setNotice('Rewind declined or cancelled')
      }
    }
  }, [proposal, b.branch])
  useEffect(() => {
    if (!notice) return
    const t = setTimeout(() => setNotice(''), 4200)
    return () => clearTimeout(t)
  }, [notice])
  useEffect(() => {
    if (!focusChat.current) return
    focusChat.current = false
    input.current?.focus({ preventScroll: true })
  }, [page, panel])
  const disabled = pending(offline || sending)
  const answer = (agree: boolean) => submit(() => boardCommand(b, 'answer', { proposal, agree }))
  const opponent = msg(b.side === 'corp' ? 'Runner' : 'Corp')
  const title = translate(r
    ? r.by === b.side ? msg('Rewind requested') : msg('{0} requests a rewind', opponent)
    : msg(page === 'history' ? 'Rewind match' : 'Table chat'))
  const conversation = (panel || page === 'chat') && (
    <>
      <Conversation snap={snap} docked={!!panel} offline={offline} opponentOnline={opponentOnline}
        unread={unread.length} read={seen} />
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (!draft.trim() || disabled || b.rematched) return
          submit(async () => {
            await rpc(spectator ? 'spectatorChat' : 'chat', { match: b.id, text: draft.trim() })
            edit((current) => (current === draft ? '' : current))
          })
        }}
      >
        <input
          ref={input}
          autoComplete="off"
          enterKeyHint="send"
          maxLength={500}
          aria-label={t('Table message')}
          placeholder={snap.allowSpectatorChat ? t('Message everyone') : translate(msg('Message the {0}', opponent))}
          value={draft}
          onFocus={() => { if (panel) open('chat') }}
          onChange={(e) => { edit(e.currentTarget.value); report('') }}
        />
        <button disabled={disabled || visibleLimit(!draft.trim(), 'input') || visibleLimit(!!b.rematched, 'status')}>{t('Send')}</button>
      </form>
      {!r && !panel && (
        <div className="chatFoot">
          <span>{b.rematched ? t('Chat closed for the rematch.') : snap.allowSpectatorChat
            ? t('Keep hidden cards secret.') : t('Only the two players can read this chat.')}</span>
          {canRewind && b.revision > 0 && (
            <button className="bare" disabled={disabled} onClick={openHistory}>{t('Rewind…')}</button>
          )}
        </div>
      )}
    </>
  )
  const toggle = (
    <button ref={chatButton} aria-label={t('Chat')} aria-haspopup={dock ? undefined : 'dialog'}
      aria-expanded={dock ? !!panel : undefined} aria-controls={panel ? id : undefined}
      className={'chatButton' + (dock ? ' bare' : '') + (unread.length ? ' incoming' : '')}
      aria-description={unread.length ? translate(msg('{0} unread', unread.length)) : undefined}
      title={unread.at(-1)?.text ?? (dock ? panel ? t('Collapse chat') : t('Expand chat') : undefined)}
      {...(panel ? { onClick: collapseChat } : openChat)}>
      <Glyph name="chat" /><span>{t('Chat')}</span>
      {!!unread.length && <b className="unreadBadge" aria-live="polite"><span key={unread.length}>{unread.length}</span></b>}
      {dock && <>
        <span className={'chatWith' + (snap.allowSpectatorChat ? ' audience' : '')}
          title={snap.allowSpectatorChat ? t('Keep hidden cards secret.') : undefined}>
          {!panel && draft ? t('Draft') : t(snap.allowSpectatorChat ? 'Players and spectators' : 'Players only')}
        </span>
        <Glyph name="chevron" />
      </>}
    </button>
  )
  return (
    <>
      {!r && canRewind && (b.winner
        ? <button aria-haspopup="dialog" disabled={pending(offline) || visibleLimit(!b.revision, 'position')} onClick={openHistory}>{t('Rewind')}</button>
        : <RewindTool snap={snap} undo={undo} offline={offline} confirmed={!!(guided && notice)} openHistory={openHistory} />)}
      {!spectator && blocked === matchErrors.reopenExpired &&
        <DisabledButton label={t('Rewind')} reason={t(blocked)}>{t('Rewind')}</DisabledButton>}
      {canChat && (dock ? createPortal(
        <ChatSplit dock={dock} expanded={!!panel} expand={value => {
          setDockOpen(value)
          open('')
        }}>
          <section className={'talk ' + (panel ? 'chatPanel ' : 'chatBar ') + b.side}
            aria-label={panel ? title : undefined}
            onKeyDown={e => {
              if (!panel) return
              e.stopPropagation()
              if (e.key === 'Escape' && !e.nativeEvent.isComposing) {
                e.preventDefault()
                collapseChat()
              }
            }}>
            {toggle}
            {panel && <div className="chatBody" id={id}>
              {conversation}
              {offline && <small role="status">{t('Reconnecting…')}</small>}
              {error && <p role="alert">{t(catalogKey(error))}</p>}
            </div>}
          </section>
        </ChatSplit>,
        dock,
      ) : toggle)}
      {canChat && !panel && !b.winner && !!recent.length && (
        <ChatPreview recent={recent} shared={!!snap.allowSpectatorChat} inline={!!dock} dismiss={dismiss}
          reply={focus => {
            // Return focus to a stable control when the dialog closes.
            chatButton.current?.focus({ preventScroll: true })
            showChat(focus)
          }} />
      )}
      {r ? (
        <button aria-haspopup="dialog" className="incoming tableNote" onClick={() => open('chat')}>
          {b.winner ? t('Review rewind') : t('Paused · Review rewind')}
        </button>
      ) : notice && (
        <small role="status" className="tableNote">
          {t(catalogKey(notice))}
        </small>
      )}
      {!panel && page &&
        createPortal(
          <Modal close={close} label={title}>
            <div className={'talk ' + b.side}>
              <h2>{title}</h2>
              {!r && snap.lastRewind && <div className="lastRewind" role="status">
                <RewindReceipt receipt={snap.lastRewind} side={b.side} />
              </div>}
              {(picking || r) && (blocked ? <p role="status">{t(blocked)}</p> : (
                <RewindControls
                  key={[b.id, b.branch, b.revision, proposal].join('/')}
                  brief={b}
                  request={r}
                  updated={historyStart.revision !== b.revision}
                  disabled={disabled}
                  answer={answer}
                  rewind={(to) => submit(() => boardCommand(b, 'rewind', { to }))}
                />
              ))}
              {conversation}
              {error && <p role="alert">{t(catalogKey(error))}</p>}
            </div>
          </Modal>,
          document.body,
        )}
    </>
  )
}
