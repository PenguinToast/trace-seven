import { catalogKey } from '../i18n/messages.ts'
import { pending as pendingRequest } from '../disabled.ts'
import { useLayoutEffect, useRef, useState } from 'react'
import { playerSections, type PlayerPrivacy } from '../../playerCard.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { routeUrl } from '../routeUrl.ts'
import { Modal } from '../shared.tsx'

const audiences = {
  private: 'Only you can open your profile.',
  link: 'Anyone with the link can open it or pass it on.',
  public: 'Anyone with the link can open your profile. Your name links to it in multiplayer rooms and in your opponents’ Recent games and Match history.',
} as const
const labels = {
  multi: 'Multiplayer record', skirmish: 'Skirmish record', solo: 'Solo progress', created: 'Published puzzles',
  identities: 'Identities played', totals: 'Play totals', recent: 'Recent results',
} as const satisfies Record<typeof playerSections[number], string>

export function Audience({ audience }: Pick<PlayerPrivacy, 'audience'>) {
  const { t, phrase } = useLanguage()
  return <span className="pcAudience">
    <Glyph name={audience === 'private' ? 'lock' : audience === 'link' ? 'link' : 'lobby'} />
    {audience === 'private' ? phrase('Private', 'Private profile')
      : audience === 'link' ? t('Link only') : phrase('Public', 'Public profile')}
  </span>
}

export function PreviewButton({ preview, reason, pending }: {
  preview(): void; reason?: string; pending?: boolean
}) {
  const { t } = useLanguage()
  const label = t('View as visitor')
  const content = <><Glyph name="watch" />{label}</>
  return reason
    ? <DisabledButton label={label} reason={t(catalogKey(reason))}>{content}</DisabledButton>
    : <button data-pc="preview" disabled={pendingRequest(pending)} onClick={preview}>{content}</button>
}

export type PrivacyDraft = { privacy: PlayerPrivacy; revision: number; rotate: boolean }

export function PrivacyEditor({ draft, set, saved, busy, online, error, cancel, save, preview }: {
  draft: PrivacyDraft; set: (draft: PrivacyDraft) => void; saved: PlayerPrivacy
  busy: boolean; online: boolean; error: string; cancel(): void; save(): void; preview(): void
}) {
  const { t, diagnostic } = useLanguage()
  const alert = useRef<HTMLParagraphElement>(null)
  useLayoutEffect(() => {
    if (error) alert.current?.scrollIntoView({ block: 'center' })
  }, [error])
  const { privacy, rotate } = draft
  const { audience } = privacy
  const update = (patch: Partial<PlayerPrivacy>) => set({ ...draft, privacy: { ...privacy, ...patch } })
  function fields(keys: readonly (keyof typeof labels)[]) {
    return keys.map(k => <label key={k}>
      <input type="checkbox" checked={privacy[k]} aria-describedby={k === 'recent' ? 'pc-recent-help' : undefined}
        onChange={e => update({ [k]: e.target.checked })} />
      {t(labels[k])}
    </label>)
  }
  return <fieldset className="pcPrivacy pcBody" disabled={pendingRequest(busy)}>
    <header className="pcRow"><h2>{t('Profile privacy')}</h2>
      <PreviewButton preview={preview} reason={online ? undefined : 'Reconnecting…'} />
    </header>
    <div className="pcAudiences" role="group" aria-label={t('Privacy')}>
      {(['private', 'link', 'public'] as const).map(key =>
        <button key={key} aria-pressed={key === audience} onClick={() => update({ audience: key })}>
          <Audience audience={key} />
        </button>)}
    </div>
    <p>{t(audiences[audience])} {audience !== 'private' && t('Visitors see your display name, portrait and banner.')}</p>
    <p>{t('Players and spectators can see your portrait in multiplayer rooms and live games.')}</p>
    {audience !== 'private' && <div className="pcPermissions">
      <section><h3>{t('Visible sections')}</h3>{fields(['multi','skirmish','solo','created'])}</section>
      {(privacy.multi || privacy.skirmish) && <section><h3>{t('Details for shared records')}</h3>
        {fields(['identities','totals','recent'])}
        <p id="pc-recent-help">{t('Recent results show only the outcome, side and finish of the last three games.')}</p>
      </section>}
    </div>}
    <p className="pcNotice"><Glyph name="lock" />{t('Visitors won’t see opponents, dates, decks or replays here. Replay sharing, public puzzles and comments keep their own visibility.')}</p>
    {saved.audience !== 'private' && (saved.audience !== audience
      ? <p role="status">{t('Changing the audience invalidates the old link.')}</p>
      : <label><input type="checkbox" checked={rotate} onChange={e => set({ ...draft, rotate: e.target.checked })} />
        {t('Replace link')} · {t('The old link will stop working.')}</label>)}
    {error && <p ref={alert} role="alert">{diagnostic(error)}</p>}
    <footer className="pcRow"><button onClick={cancel}>{t('Cancel')}</button>
      {online ? <button className="primary" onClick={save}>{t('Save')}</button>
        : <DisabledButton label={t('Save')} reason={t('Reconnecting…')}>{t('Save')}</DisabledButton>}
    </footer>
  </fieldset>
}

export function PlayerLink({ playerKey, audience, close }: { playerKey: string; audience: PlayerPrivacy['audience']; close(): void }) {
  const { t } = useLanguage()
  const [message, setMessage] = useState('')
  const field = useRef<HTMLInputElement>(null)
  const url = new URL(routeUrl({ page: 'profile', playerKey }), location.origin).href
  const select = () => requestAnimationFrame(() => field.current?.select())
  async function copy() {
    try {
      await navigator.clipboard.writeText(url)
      setMessage('Link copied')
    } catch {
      field.current?.focus()
      select()
      setMessage('Select the link and copy it from the field.')
    }
  }
  return <Modal close={close} label={t('Profile link')}>
    <h2>{t('Profile link')}</h2>
    <p>{t(audiences[audience])}</p>
    <input ref={field} aria-label={t('Profile link')} readOnly value={url} onFocus={select} onClick={select} />
    <p role="status">{message && t(catalogKey(message))}</p>
    <button className="primary" onClick={copy}><Glyph name="copy" />{t('Copy link')}</button>
  </Modal>
}
