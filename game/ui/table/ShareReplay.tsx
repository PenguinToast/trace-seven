import { catalogKey } from '../i18n/messages.ts'
import { display } from '../i18n/slots.ts'
import { type NativeDisabled, pending } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { neuralLevel, rewindBlock, type Brief, type ReplayLink, type Tape } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { sharedReplayPath } from '../routeUrl.ts'
import { Modal } from '../shared.tsx'
import { Perspectives } from './Perspectives.tsx'
import './shareReplay.css'

type Options = { game: Brief; move?: number; legacy?: boolean; view?: Tape['perspective'] }

export function ShareReplay({ game, move, legacy, view, disabled, pause, label }: Options & {
  disabled: NativeDisabled; pause?: () => void; label?: boolean
}) {
  const { t } = useLanguage()
  const [open, show] = useState(false)
  if (game.level === neuralLevel) return null
  return <>
    <button className="shareReplay" aria-label={t('Share replay')} aria-haspopup="dialog"
      title={t('Share replay')} disabled={disabled} onClick={() => { pause?.(); show(true) }}>
      <Glyph name="share" />{label && t('Share replay')}
    </button>
    {open && createPortal(<Sharing key={game.id + ':' + game.branch} {...{ game, move, legacy, view }}
      close={() => show(false)} />, document.body)}
  </>
}

function Sharing({ game, move = 0, legacy, view, close }: Options & { close: () => void }) {
  const { t, locale } = useLanguage()
  const { id: match, branch } = game
  const chooseView = !game.room && game.shared
  const [link, setLink] = useState<ReplayLink | null>()
  const [perspective, choose] = useState(chooseView && view ? view : game.side)
  const [guests, allow] = useState(false)
  const [moment, startHere] = useState(move > 0)
  const [busy, wait] = useState(false)
  const [error, report] = useState('')
  const [notice, announce] = useState('')
  const [copied, mark] = useState('')
  const address = useRef<HTMLInputElement>(null)
  const until = game.guestExpiresAt ?? game.replayExpiresAt
  useEffect(() => {
    let active = true
    rpc<ReplayLink | null>('replayLink', { match, branch }).then(current => {
      if (!active) return
      setLink(current)
      if (current) {
        choose(current.perspective)
        allow(current.guests)
      }
    }, e => { if (active) report(e.message) })
    return () => { active = false }
  }, [match, branch])

  const changed = link && (link.guests !== guests || link.perspective !== perspective)
  const url = link && !changed ? location.origin + sharedReplayPath(match, link.key, moment ? move : 0, legacy) : ''
  async function save(revoke = false) {
    wait(true)
    report('')
    announce('')
    try {
      const result = await rpc<ReplayLink | null>('setReplayLink', { match, branch, key: link?.key ?? null,
        ...(revoke ? { revoke: true } : { guests, perspective }) })
      setLink(result)
      mark('')
      announce(revoke ? 'Link revoked. It can no longer be opened.' : link ? 'Link replaced. The old link no longer works.' : 'Link created.')
    } catch (e) {
      report((e as Error).message)
    } finally {
      wait(false)
    }
  }
  function selectAddress() {
    // WebKit places the caret after dispatching the tap on a read-only field.
    const field = address.current
    if (field) requestAnimationFrame(() => {
      if (document.activeElement === field) field.setSelectionRange(0, field.value.length)
    })
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(url)
      mark(url)
    } catch {
      mark('')
      address.current?.focus()
      announce('Select the link and copy it from the field.')
    }
  }

  return <Modal label={t('Share replay')} close={close}>
    <div className="replaySharing">
      <h2>{t('Share replay')}</h2>
      {link === undefined && !error && <p role="status">{t('Checking link…')}</p>}
      {link !== undefined && <>
        {chooseView && <Perspectives value={perspective} choose={choose} disabled={pending(busy)} />}
        <p>{perspective === 'omni' ? t('Both hands, facedown cards and deck order are visible.')
          : t('The link shows the {side} view, including private cards and decisions.', { side: t(sideName(perspective)) })}
          {game.room && ' ' + t('Your opponent’s private view and table chat stay out of the link.')}</p>
        <label><input type="checkbox" checked={guests} disabled={pending(busy)} onChange={e => allow(e.target.checked)} />
          {t('Allow guests to watch')}</label>
        <p className="shareScope">{guests ? t('Anyone with the link') : t('Any signed-in player with the link')} {t('can watch and download the entire replay.')}
          {until && ' ' + t('Access ends {0}.', { 0: display(new Date(until).toLocaleDateString(locale)) })}</p>
        {move > 0 && <label><input type="checkbox" checked={moment} onChange={e => startHere(e.target.checked)} />
          {t('Start at move')} {move}</label>}
        {game.room && !link && !rewindBlock(game) && <p>{t('Creating a link permanently closes rewind for both players.')}</p>}
        {changed && <p>{t('Replacing this link disables all earlier links you made for this replay, including links to other moves.')}</p>}
        {url ? <div className="replayAddress">
          <input ref={address} aria-label={t('Replay link')} readOnly value={url} onFocus={selectAddress} onClick={selectAddress} />
          <button className="primary" disabled={pending(busy)} onClick={copy}>
            <Glyph name={copied === url ? 'check' : 'copy'} />{copied === url ? t('Copied') : t('Copy link')}
          </button>
        </div> : <button className="primary" disabled={pending(busy)} onClick={() => save()}>
          {link ? t('Replace link') : t('Create link')}
        </button>}
        {link && <button className="bare" disabled={pending(busy)} onClick={() => save(true)}>{t('Revoke link')}</button>}
      </>}
      {notice && <p role="status">{t(catalogKey(notice))}</p>}
      {error && <p role="alert">{t(catalogKey(error))}</p>}
    </div>
  </Modal>
}
