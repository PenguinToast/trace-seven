import { useEffect, useState } from 'react'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { Modal } from './shared.tsx'
import { local, sameJson } from './storage.ts'

const browser = document.querySelector<HTMLMetaElement>('meta[name="game-build"]')?.content
const viewedKey = 'lastReviewedBuild'

function BuildTime({ at }: { at: number }) {
  const date = new Date(at)
  return <time dateTime={date.toISOString()} title={date.toString()}>
    {date.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })}
  </time>
}

function Highlights({ notes }: { notes: ReleaseNotes }) {
  return <>
    <h3>{notes.title}</h3>
    <ul>{notes.changes.map(change => <li key={change}>{change}</li>)}</ul>
  </>
}

function EarlierBuild({ build, sameNotes }: { build: Release; sameNotes: boolean }) {
  return <section>
    <div className="releaseStamp">
      <strong>#{build.number}</strong>
      <code>{build.commit.slice(0, 8)}</code>
      {build.firstLive && <BuildTime at={build.firstLive} />}
    </div>
    {!sameNotes && <Highlights notes={build.notes} />}
  </section>
}

function Notes({ info, offline, refresh }: { info: ReleaseInfo; offline: boolean; refresh: boolean }) {
  const { live, earlier } = info
  return <article className="releaseNotes">
    <h2>What’s new</h2>
    <div className="releaseStamp">
      <strong>{live.number ? 'Build #' + live.number : 'Local build'}</strong>
      {live.commit
        ? <code title={live.commit}>Commit {live.commit.slice(0, 8)}</code>
        : info.browser && <code title={info.browser}>UI {info.browser.slice(0, 8)}</code>}
    </div>
    <div className="releaseTime">
      {live.firstLive ? 'First live ' : 'Server started '}
      <BuildTime at={live.firstLive ?? info.started} />
    </div>
    {offline && <p>Reconnecting. This is the last server you played on.</p>}
    {refresh && <div className="refreshGame">
      <p>This tab and the server are running different game files. Refresh when you’re ready.</p>
      <button className="primary" onClick={() => location.reload()}>Refresh game</button>
    </div>}
    {earlier.length > 0 && sameJson(live.notes, earlier[0].notes) && (
      <p>Highlights are unchanged since build #{earlier[0].number}.</p>
    )}
    <Highlights notes={live.notes} />
    {earlier.length > 0 && <details className="releaseHistory">
      <summary>Earlier builds</summary>
      {earlier.map((build, i) => <EarlierBuild
        key={build.number}
        build={build}
        sameNotes={sameJson(build.notes, (earlier[i - 1] ?? live).notes)}
      />)}
    </details>}
  </article>
}

export function BuildBadge({ info, online }: { info: ReleaseInfo; online: boolean }) {
  const [open, setOpen] = useState(false)
  const [viewed, setViewed] = useState(() => Number(local.get(viewedKey)) || 0)
  const number = info.live.number
  const unread = number > viewed
  const refresh = online && !!browser && !!info.browser && browser !== info.browser
  useEffect(() => {
    if (!open || !unread) return
    const latest = Math.max(number, Number(local.get(viewedKey)) || 0)
    local.set(viewedKey, String(latest))
    setViewed(latest)
  }, [open, unread, number])
  const status = refresh ? 'Refresh' : unread ? 'New' : 'Notes'
  return <>
    <button className="releaseLink" aria-haspopup="dialog"
      aria-label={`What’s new in ${number ? 'build ' + number : 'the local build'} · ${status}`}
      onClick={() => setOpen(true)}>
      <span>{number ? <><span className="releaseFull">Build </span>#{number}</> : 'Local'}</span>
      <span className={'releaseStatus' + (refresh ? ' needsRefresh' : '')}>{status}</span>
    </button>
    {open && <Modal label="What’s new" close={() => setOpen(false)}>
      <Notes info={info} offline={!online} refresh={refresh} />
    </Modal>}
  </>
}
