import { catalogKey } from './i18n/messages.ts'
import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { fetchPack } from '../browserData.ts'
import { errorMessage, ReplayReadError } from '../engine/messageError.ts'
import { useLanguage } from './i18n/language.tsx'
import type { Catalog } from './i18n/translator.ts'
import { prefetchUpdate } from './prefetchUpdate.ts'
import { Icon, Modal } from './shared.tsx'
import { local, tab } from './storage.ts'
import type { Route } from './routeUrl.ts'

const browser = globalThis.document?.querySelector<HTMLMetaElement>('meta[name="game-build"]')?.content
const viewedKey = 'lastReviewedBuild'
const dismissedKey = 'dismissedBrowserUpdate'
const retryKey = 'replayBuildRetry'

function browserUpdate(info: ReleaseInfo, online: boolean) {
  return online && browser && info.browser !== browser ? info.browser : undefined
}

const replayRefresh = 'Refresh to retry this replay'
const replayUpdate = (build: string | undefined, error: unknown) => error instanceof ReplayReadError ? build : undefined
const Update = createContext<{
  update?: string
  notice?: string
  dismiss: () => void
  offer: (error: unknown) => string | undefined
}>({ dismiss: () => {}, offer: () => undefined })

export function BrowserUpdates({ info, online, route, children }: { info?: ReleaseInfo; online: boolean; route: Route; children: ReactNode }) {
  const [dismissed, setDismissed] = useState(() => tab.get(dismissedKey))
  const [failed, setFailed] = useState<{ build: string; route: Route }>()
  const update = info && browserUpdate(info, online)
  useEffect(() => {
    if (update && update !== dismissed && info?.opening) return prefetchUpdate(info.opening)
  }, [update, dismissed, info?.opening])
  // A replay request can finish after reconnecting to a new build.
  const latest = useRef(update)
  useLayoutEffect(() => {
    latest.current = update
    if (online && browser && info?.browser === browser) tab.set(retryKey, null)
  }, [update, online, info?.browser])

  const retry = failed?.route === route && failed.build === update ? failed : undefined
  useEffect(() => {
    if (!retry || document.querySelector('dialog[open]')) return
    // Only reload a replay we can reopen from its URL. The player has
    // committed the requested perspective and move before this effect.
    const r = retry.route
    if (!(r.page === 'shared' || (r.page === 'table' && r.replay) || (r.page === 'admin' && r.adminTable?.mode === 'replay'))) return
    // If the rollout serves the same files again, or tab storage is
    // blocked, leave Refresh available instead of looping.
    if (!tab.get(retryKey) && tab.set(retryKey, retry.build)) location.reload()
  }, [retry])
  function dismiss() {
    tab.set(dismissedKey, update ?? null)
    setDismissed(update ?? null)
    setFailed(undefined)
  }
  function offer(error: unknown) {
    const build = replayUpdate(latest.current, error)
    if (!build) return
    tab.set(dismissedKey, null)
    setDismissed(null)
    setFailed({ build, route })
    return replayRefresh
  }
  const notice = !update || dismissed === update ? undefined : retry ? replayRefresh : 'Update available'
  return <Update.Provider value={{ update, notice, dismiss, offer }}>{children}</Update.Provider>
}

export const useReplayRefresh = () => useContext(Update).offer

function RefreshGame() {
  const { t } = useLanguage()
  return <button className="refreshNow" aria-label={t('Refresh game')} onClick={() => location.reload()}>
    <Icon name="retry" />{t('Refresh')}
  </button>
}

// Native dialogs cover the floating notice. Offer the same action there.
export function ReplayProblem({ error, retry }: { error: Error; retry?: ReactNode }) {
  const { t, diagnostic } = useLanguage()
  return replayUpdate(useContext(Update).update, error)
    ? <>{t(replayRefresh)} <RefreshGame /></>
    : <>{diagnostic(errorMessage(error))} {retry}</>
}

export function UpdateNotice({ localReplay }: { localReplay: boolean }) {
  const { t } = useLanguage()
  const { notice, dismiss } = useContext(Update)
  if (!notice) return null

  return <div className="updateNotice" role="status" aria-label={t('Update available')}>
    <strong>{t(catalogKey(notice))}</strong>
    {localReplay && <span>{t('Refresh closes this replay')}</span>}
    <RefreshGame />
    <button className="bare" aria-label={t('Dismiss update')} title={t('Dismiss update')} onClick={dismiss}><Icon name="close" /></button>
  </div>
}

function BuildTime({ at }: { at: number }) {
  const { locale } = useLanguage()
  const date = new Date(at)
  return <time dateTime={date.toISOString()} title={date.toLocaleString(locale, { dateStyle: 'full', timeStyle: 'long' })}>
    {date.toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })}
  </time>
}

const NoteTranslations = createContext<Catalog | undefined>(undefined)

function Highlights({ notes }: { notes: ReleaseNotes }) {
  const { t } = useLanguage()
  const translations = useContext(NoteTranslations)
  // Combined releases use the shared Highlights label. An older server
  // or a failed download can still show every original title and bullet.
  const text = (key: string) => translations && Object.hasOwn(translations, key) && typeof translations[key] === 'string'
    ? translations[key] : t(catalogKey(key))
  if (!notes.changes.length) return <p>{t('No new release notes for this build.')}</p>
  return <>
    <h3>{text(notes.title)}</h3>
    <ul>{notes.changes.map((change, index) => <li key={index}>{text(change)}</li>)}</ul>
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

function ReleaseHistory({ builds }: { builds: Release[] }) {
  const { t } = useLanguage()
  // A build can include many translated entries. Format the older ones
  // only when requested, and keep them for the next toggle.
  const [loaded, setLoaded] = useState(false)
  return <details className="releaseHistory" onToggle={e => {
    if (e.currentTarget.open) setLoaded(true)
  }}>
    <summary>{t('Earlier builds')}</summary>
    {loaded && builds.map(build => <EarlierBuild key={build.number} build={build} />)}
  </details>
}

function Notes({ info, featured, offline, refresh }: { info: ReleaseInfo; featured?: Release; offline: boolean; refresh: boolean }) {
  const { t, phrase, locale } = useLanguage()
  // Notes follow the connected server, independently of the game's
  // pinned language. Never apply a late result to a new build or locale.
  const hash = featured && locale !== 'en' ? info.notes?.[locale] : undefined
  const [loaded, setLoaded] = useState<{ hash: string; catalog: Catalog }>()
  useEffect(() => {
    if (!hash) return
    let current = true
    fetchPack<Catalog>('/static/' + hash + '.json', hash).then(
      catalog => { if (current) setLoaded({ hash, catalog }) },
      () => { /* Keep the original text. Reopening retries the download. */ },
    )
    return () => { current = false }
  }, [hash])
  const { live } = info
  const earlier = info.earlier.filter(build => build !== featured)
  return <article className="releaseNotes">
    <h2>{t('What’s new')}</h2>
    <div className="releaseStamp">
      <strong>{live.number ? t('Build') + ' #' + live.number : t('Local build')}</strong>
      {live.commit
        ? <code title={live.commit}>{phrase('Commit', 'Revision')} {live.commit.slice(0, 8)}</code>
        : info.browser && <code title={info.browser}>{t('UI')} {info.browser.slice(0, 8)}</code>}
      <span className="releaseTime">
        {t(live.firstLive ? 'First live' : 'Server started')}{' '}
        <BuildTime at={live.firstLive ?? info.started} />
      </span>
    </div>
    {offline && <p>{t('Reconnecting. This is the last server you played on.')}</p>}
    {refresh && <div className="refreshGame">
      <p>{t('This tab and the server are running different game files. Refresh when you’re ready.')}</p>
      <button className="primary" onClick={() => location.reload()}>{t('Refresh game')}</button>
    </div>}
    <NoteTranslations.Provider value={loaded?.hash === hash ? loaded?.catalog : undefined}>
      <Highlights notes={live.notes} />
      {featured && featured !== live && <EarlierBuild build={featured} />}
      {earlier.length > 0 && <ReleaseHistory builds={earlier} />}
    </NoteTranslations.Provider>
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
