import { pending, visibleLimit } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { useState } from 'react'
import { bugTextLimit, type BugReport } from '../protocol.ts'
import type { View } from '../types.ts'
import { joinMessages, msg, type Message } from '../engine/messages.ts'
import { errorMessage } from '../engine/messageError.ts'
import { rpc } from './client.ts'
import { sideName } from './playerName.ts'
import { Glyph } from './icons.tsx'
import { DiscordLink } from './DiscordLink.tsx'
import './bugReport.css'

export function ReportButton({ open }: { open: () => void }) {
  const { t } = useLanguage()
  return <button type="button" className="reportLink bare" aria-haspopup="dialog" onClick={open}>
    <Glyph name="bug" /> {t('Report a bug')}
  </button>
}

function positionLabel(position: NonNullable<BugReport['position']>, view: View) {
  const seat = position.perspective === 'omni' ? 'Both sides' : sideName(position.perspective)
  const when = view.winner ? msg('Final board') : view.turn ? msg('Turn {0}', view.turn) : msg('Opening hands')
  const move = position.move === undefined ? msg('Step {0}', position.step) : msg('Replay move {0}', position.move)
  return joinMessages([msg(seat), when, move])
}

export function ReportForm({ page, position, shown, online, close }: {
  page: BugReport['page']; position?: BugReport['position']; shown?: View
  online: boolean; close: () => void
}) {
  const { t, translate, diagnostic } = useLanguage()
  // Freeze the reference the player saw when opening this form. The opponent
  // can move while they type. Never serialize the view or the current URL.
  const [context] = useState(() => ({
    page, position,
    build: document.querySelector<HTMLMetaElement>('meta[name="game-build"]')?.content,
    width: window.innerWidth, height: window.innerHeight,
  }))
  const [label] = useState(() => position && shown && positionLabel(position, shown))
  const [link, attach] = useState(!!label)
  const [description, write] = useState('')
  const [sending, send] = useState(false)
  const [error, fail] = useState<string | Message>('')
  const [receipt, received] = useState('')
  const blocked = pending(!online || sending) || visibleLimit(!description.trim(), 'input')
  async function submit() {
    if (blocked) return
    send(true)
    fail('')
    try {
      const report: BugReport = { ...context, description: description.trim(), position: link ? context.position : undefined }
      received(await rpc<string>('reportBug', report))
    } catch (error) {
      fail(errorMessage(error))
    } finally {
      send(false)
    }
  }
  if (receipt) return <section className="bugReport" role="status">
    <h2>{t('Report sent')}</h2>
    <p>{t('Thank you. Your report number is')} <code>{receipt}</code>.</p>
    <div className="reportActions"><button className="primary" autoFocus onClick={close}>{t('Done')}</button></div>
  </section>
  return <form className="bugReport" onSubmit={e => { e.preventDefault(); submit() }}>
    <h2>{t('Report a bug')}</h2>
    <label className="reportStory">{t('What went wrong?')}
      <textarea rows={4} maxLength={bugTextLimit} value={description} readOnly={sending}
        placeholder={t('Describe your last action, what happened and what you expected. Include card names if helpful.')}
        onChange={e => write(e.target.value)} />
    </label>
    {label && <label className="linkPosition">
      <input type="checkbox" checked={link} disabled={pending(sending)} onChange={e => attach(e.target.checked)} />
      <span>{t('Link this match position')}<span>{translate(label)}</span></span>
    </label>}
    <p className="reportNote">{t('The server operator receives your report, page name, build and window size privately.')}
      {link && ' ' + t('They can look up the saved match, including hidden cards.')}
      {context.page === 'file' && ' ' + t('Your replay file stays on this device.')}
    </p>
    {error && <p role="alert">{diagnostic(error)}</p>}
    {!online && <p role="status">{t('Reconnecting. Keep this form open to send your report.')}</p>}
    <div className="reportActions">
      {description.length > bugTextLimit - 300 && <small>{description.length} / {bugTextLimit}</small>}
      <button type="button" onClick={close}>{sending ? t('Close') : t('Cancel')}</button>
      <button type="submit" className="primary" disabled={blocked}>{sending ? t('Sending…') : t('Send report')}</button>
    </div>
    <div className="reportCommunity">
      {t('Prefer a public discussion?')}
      <DiscordLink />
    </div>
  </form>
}
