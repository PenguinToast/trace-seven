import { pending, type NativeDisabled, visibleLimit } from './disabled.ts'
import { useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { errorMessage } from '../engine/messageError.ts'
import { puzzleCommentLimit, type PuzzleComment, type PuzzleComments, type PuzzleSummaryStats } from '../puzzles/social.ts'
import { AccountButton } from './account.tsx'
import { rpc } from './client.ts'
import { useLanguage } from './i18n/language.tsx'
import { Glyph } from './icons.tsx'
import type { SessionControl } from './profile.ts'
import { Modal } from './shared.tsx'
import { Readout } from './table/Readout.tsx'
import './puzzleActivity.css'

type Summaries = Partial<Record<string, PuzzleSummaryStats>>
const summaries = (puzzles: string[]) => rpc<Summaries>('puzzleStats', { puzzles })

// Keep changing counts out of the cached catalog. Fetch just the visible
// page, and update it when the player opens a discussion or posts there.
export function usePuzzleSummaries(ids: string[]) {
  const page = ids.join(' ')
  const [values, set] = useState<Summaries>({})
  useEffect(() => {
    if (!page) return
    let current = true
    // Typing in the catalog search can change the page on every keystroke.
    const timer = setTimeout(() => summaries(page.split(' ')).then(
      result => { if (current) set(result) },
      () => { if (current) set({}) },
    ), 160)
    return () => { current = false; clearTimeout(timer) }
  }, [page])
  return {
    values,
    update: (id: string, value?: PuzzleSummaryStats) => set(old => ({ ...old, [id]: value })),
  }
}

type Activity = {
  id: string
  title: string
  account: SessionControl
  disabled: NativeDisabled
  summary?: ReturnType<typeof usePuzzleSummaries>
}

export function PuzzleActivityButton(props: Activity) {
  const { t, locale } = useLanguage()
  const [open, show] = useState(false)
  const { title, disabled, summary, id } = props
  const stats = summary?.values[id]
  const label = t('Stats & comments')
  return <>
    <button className="puzzleActivityButton" disabled={disabled} onClick={() => show(true)}
      aria-haspopup="dialog" title={label} aria-label={label + ' · ' + title}
      aria-description={stats && [t('Solvers'), stats.solvers, t('Comments'), stats.comments].join(' ')}>
      {stats ? <>
        <span><Glyph name="trophy" /> {t('Solvers')} <b>{stats.solvers.toLocaleString(locale)}</b></span>
        <span><Glyph name="chat" /> {t('Comments')} <b>{stats.comments.toLocaleString(locale)}</b></span>
      </> : <><Glyph name="chat" /> <span>{label}</span></>}
    </button>
    {open && createPortal(<Discussion key={id} {...props} close={() => show(false)} />, document.body)}
  </>
}

function Totals({ stats }: { stats: PuzzleSummaryStats }) {
  const { t, locale } = useLanguage()
  const values = [
    ['players', t('Players'), t('Each account or guest profile counts once, after its first move.')],
    ['solvers', t('Solvers'), t('Players who solved this puzzle at least once.')],
    ['rewinds', t('Rewinds'), t('Each use of {back} or {rewind} since tracking began counts once.', {
      back: t('Step back'), rewind: t('Rewind'),
    })],
    ['restarts', t('Restarts'), t('Total uses of {restart} since tracking began.', { restart: t('Restart') })],
  ] as const
  return <div className="puzzleTotals">
    {values.map(([key, label, help]) => {
      const total = stats[key].toLocaleString(locale)
      return <Readout key={key} data-stat={key} preferAbove localizedLabel label={label}
        aria-label={label + ' · ' + total} help={<>{help}</>}>
        <b>{total}</b><span>{label}</span>
      </Readout>
    })}
  </div>
}

function Comment({ item, remove, disabled }: { item: PuzzleComment; remove(): void; disabled: NativeDisabled }) {
  const { t, locale } = useLanguage()
  const [confirm, ask] = useState(false)
  const date = new Date(item.at)
  return <article>
    <header>
      <bdi>{item.name}</bdi>
      {item.author && <small>{t('Author')}</small>}
      <time dateTime={date.toISOString()} title={date.toLocaleString(locale)}>{date.toLocaleDateString(locale)}</time>
      {item.canDelete && <button className="bare" disabled={disabled} onClick={() => ask(true)}
        aria-haspopup="dialog" aria-label={t('Delete')} title={t('Delete')}>
        <Glyph name="delete" />
      </button>}
    </header>
    <div dir="auto">{item.text}</div>
    {confirm && <Modal label={t('Delete comment?')} close={() => ask(false)}>
      <h2>{t('Delete comment?')}</h2>
      <p dir="auto">{item.text}</p>
      <div className="puzzleRow">
        <button onClick={() => ask(false)}>{t('Cancel')}</button>
        <button disabled={disabled} onClick={() => { ask(false); remove() }}>{t('Delete')}</button>
      </div>
    </Modal>}
  </article>
}

function Discussion({ id, title, account, disabled, summary, close }: Activity & { close(): void }) {
  const { t, diagnostic, locale } = useLanguage()
  const [stats, update] = useState<PuzzleSummaryStats>()
  const [comments, setPage] = useState<PuzzleComments>()
  const [shown, show] = useState(false)
  const [message, edit] = useState('')
  const [loading, wait] = useState(true)
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  const alert = useRef<HTMLDivElement>(null)
  const toggle = useRef<HTMLButtonElement>(null)
  const busy = loading || disabled
  const label = t('Stats & comments')
  async function run(work: () => Promise<void>) {
    wait(true)
    fail('')
    try {
      await work()
    } catch (e) {
      const error = errorMessage(e)
      if (error === 'This puzzle is no longer available.') {
        update(undefined)
        summary?.update(id, undefined)
        setPage(undefined)
        show(false)
      }
      fail(error)
    } finally {
      wait(false)
    }
  }
  async function read(before?: number) {
    const page = await rpc<PuzzleComments>('puzzleComments', { puzzle: id, before })
    setPage(prev => before && prev ? { ...page, comments: [...prev.comments, ...page.comments] } : page)
  }
  async function refresh(includeComments = shown) {
    const current = (await summaries([id]))[id]
    update(current)
    summary?.update(id, current)
    if (!current) throw Error('This puzzle is no longer available.')
    if (includeComments) await read()
  }
  useEffect(() => { void run(() => refresh(false)) }, [])
  useEffect(() => { alert.current?.scrollIntoView({ block: 'nearest' }) }, [error])
  function post() {
    void run(async () => {
      await rpc('postPuzzleComment', { puzzle: id, text: message.trim() })
      edit('')
      await refresh()
    })
  }
  function remove(n: number) {
    void run(async () => {
      await rpc('deletePuzzleComment', { puzzle: id, n })
      await refresh()
      toggle.current?.focus()
    })
  }
  return <Modal label={label} close={close}>
    <section className="puzzleActivity" aria-busy={loading}>
      <header>
        <small>{label}</small>
        <h2 dir="auto">{title}</h2>
      </header>
      {stats && <>
        <Totals stats={stats} />
        <button ref={toggle} className="puzzleCommentsToggle" aria-expanded={shown} disabled={disabled}
          onClick={() => {
            show(!shown)
            if (!shown && !loading) void run(() => refresh(true))
          }}>
          <Glyph name="chat" />
          <span>
            <b>{t('Comments')} · {stats.comments.toLocaleString(locale)}</b>
            <small>{t('Comments may reveal the solution.')}</small>
          </span>
          <Glyph name="chevron" />
        </button>
        {shown && <>
          {account.session.user ? <form onSubmit={e => { e.preventDefault(); if (!busy && message.trim()) post() }}>
            <label>
              <span>{t('Your comment')} · <bdi>{account.session.user}</bdi></span>
              <textarea aria-label={t('Your comment')} dir="auto" rows={2} maxLength={puzzleCommentLimit}
                readOnly={busy} value={message} onChange={e => edit(e.currentTarget.value)} />
            </label>
            <div>
              <small>{message.length} / {puzzleCommentLimit}</small>
              <button type="submit" disabled={pending(busy) || visibleLimit(!message.trim(), 'input')}>{t('Post comment')}</button>
            </div>
          </form> : <div className="commentSignIn">
            {t('Sign in to comment.')} <AccountButton account={account} online={!disabled} />
          </div>}
          {comments && <div className="puzzleComments">
            {comments.comments.map(item => <Comment key={item.n} item={item} disabled={pending(busy)} remove={() => remove(item.n)} />)}
            {comments.more && <button disabled={pending(busy)} onClick={() => void run(() => read(comments.comments.at(-1)!.n))}>
              {t('Load more')}
            </button>}
          </div>}
        </>}
      </>}
      {loading && <p role="status">{t('Loading…')}</p>}
      {error && <div ref={alert} role="alert">
        {diagnostic(error)} <button disabled={pending(busy)} onClick={() => void run(() => refresh())}>{t('Try again')}</button>
      </div>}
    </section>
  </Modal>
}
