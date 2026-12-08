import { useEffect, useState } from 'react'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { useLanguage } from './i18n/language.tsx'
import { Icon, Modal } from './shared.tsx'
import { local, tab } from './storage.ts'

const browser = document.querySelector<HTMLMetaElement>('meta[name="game-build"]')?.content
const viewedKey = 'lastReviewedBuild'
const dismissedKey = 'dismissedBrowserUpdate'

function browserUpdate(info: ReleaseInfo, online: boolean) {
  return online && browser && info.browser !== browser ? info.browser : undefined
}

export function UpdateNotice({ info, online, localReplay }: { info: ReleaseInfo; online: boolean; localReplay: boolean }) {
  const { t } = useLanguage()
  const [dismissed, setDismissed] = useState(() => tab.get(dismissedKey))
  const update = browserUpdate(info, online)
  if (!update || dismissed === update) return null

  return <div className="updateNotice" role="status" aria-label={t('Update available')}>
    <strong>{t('Update available')}</strong>
    {localReplay && <span>{t('Refresh closes this replay')}</span>}
    <button className="refreshNow" aria-label={t('Refresh game')} onClick={() => location.reload()}>
      <Icon name="retry" />{t('Refresh')}
    </button>
    <button className="bare" aria-label={t('Dismiss update')} title={t('Dismiss update')} onClick={() => {
      tab.set(dismissedKey, update)
      setDismissed(update)
    }}><Icon name="close" /></button>
  </div>
}

function BuildTime({ at }: { at: number }) {
  const { locale } = useLanguage()
  const date = new Date(at)
  return <time dateTime={date.toISOString()} title={date.toLocaleString(locale, { dateStyle: 'full', timeStyle: 'long' })}>
    {date.toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })}
  </time>
}

function Highlights({ notes }: { notes: ReleaseNotes }) {
  const { t } = useLanguage()
  if (!notes.changes.length) return <p>{t('No new release notes for this build.')}</p>
  return <>
    <h3>{t(notes.title)}</h3>
    <ul>{notes.changes.map((change, index) => <li key={index}>{t(change)}</li>)}</ul>
  </>
}

function EarlierBuild({ build }: { build: Release }) {
  return <section>
    <div className="releaseStamp">
      <strong>#{build.number}</strong>
      <code>{build.commit.slice(0, 8)}</code>
      {build.firstLive && <BuildTime at={build.firstLive} />}
    </div>
    <Highlights notes={build.notes} />
  </section>
}

function Notes({ info, featured, offline, refresh }: { info: ReleaseInfo; featured?: Release; offline: boolean; refresh: boolean }) {
  const { t, phrase } = useLanguage()
  const { live } = info
  const earlier = info.earlier.filter(build => build !== featured)
  return <article className="releaseNotes">
    <h2>{t('What’s new')}</h2>
    <div className="releaseStamp">
      <strong>{live.number ? t('Build') + ' #' + live.number : t('Local build')}</strong>
      {live.commit
        ? <code title={live.commit}>{phrase('Commit', 'Revision')} {live.commit.slice(0, 8)}</code>
        : info.browser && <code title={info.browser}>{t('UI')} {info.browser.slice(0, 8)}</code>}
    </div>
    <div className="releaseTime">
      {t(live.firstLive ? 'First live' : 'Server started')}{' '}
      <BuildTime at={live.firstLive ?? info.started} />
    </div>
    {offline && <p>{t('Reconnecting. This is the last server you played on.')}</p>}
    {refresh && <div className="refreshGame">
      <p>{t('This tab and the server are running different game files. Refresh when you’re ready.')}</p>
      <button className="primary" onClick={() => location.reload()}>{t('Refresh game')}</button>
    </div>}
    <Highlights notes={live.notes} />
    {featured && featured !== live && <EarlierBuild build={featured} />}
    {earlier.length > 0 && <details className="releaseHistory">
      <summary>{t('Earlier builds')}</summary>
      {earlier.map(build => <EarlierBuild key={build.number} build={build} />)}
    </details>}
  </article>
}

export function BuildBadge({ info, online }: { info: ReleaseInfo; online: boolean }) {
  const { t } = useLanguage()
  const [open, setOpen] = useState(false)
  const [viewed, setViewed] = useState(() => Number(local.get(viewedKey)) || 0)
  const number = info.live.number
  // A maintenance build can sit above highlights the player hasn't seen yet.
  const featured = [info.live, ...info.earlier].find(build => build.notes.changes.length)
  const highlighted = featured?.number ?? 0
  const unread = highlighted > viewed
  const refresh = !!browserUpdate(info, online)
  useEffect(() => {
    if (!open || !unread) return
    const latest = Math.max(highlighted, Number(local.get(viewedKey)) || 0)
    local.set(viewedKey, String(latest))
    setViewed(latest)
  }, [open, unread, highlighted])
  const status = t(refresh ? 'Refresh' : unread ? 'New' : 'Notes')
  const label = number ? t('What’s new in build {number}', { number }) : t('What’s new in the local build')
  return <>
    <button className="releaseLink" aria-haspopup="dialog"
      aria-label={label + ' · ' + status}
      onClick={() => setOpen(true)}>
      <span>{number ? <><span className="releaseFull">{t('Build')} </span>#{number}</> : t('Local')}</span>
      <span className={'releaseStatus' + (refresh ? ' needsRefresh' : '')}>{status}</span>
    </button>
    {open && <Modal label={t('What’s new')} close={() => setOpen(false)}>
      <Notes info={info} featured={featured} offline={!online} refresh={refresh} />
    </Modal>}
  </>
}
