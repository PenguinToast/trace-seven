import { pending as pendingRequest } from '../disabled.ts'
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import { errorMessage } from '../../engine/messageError.ts'
import { openExpired, replayExpired } from '../../protocol.ts'
import { communityPageSize, type CommunityPuzzle, type DraftSummary } from '../../puzzles/author.ts'
import type { PuzzleListing } from '../../puzzles/listing.ts'
import { puzzleGoalMessage } from '../../puzzles/messages.ts'
import { blank, sample } from '../../puzzles/starters.ts'
import type { PublishedPuzzle } from '../../puzzles/types.ts'
import type { PuzzlePage } from '../../routes.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { Frame, SignInPrompt, type SessionFrame } from '../Frame.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { allPuzzles, levels, puzzleDuration } from '../puzzleLibrary.ts'
import { PuzzleActivityButton } from '../PuzzleActivity.tsx'
import { PuzzleLead, PuzzleLibrary } from '../puzzles.tsx'
import { Modal } from '../shared.tsx'
import { accountStorageKey, tab } from '../storage.ts'
import { DraftEditor } from './DraftEditor.tsx'
import { Publication, ShareLink } from './Publication.tsx'
import { communityPuzzles, deleteDraft, drafts, getDraft, importDraft, saveDraft, sharedPuzzle } from './client.ts'
import './library.css'

type Panel = { frame: SessionFrame; bar: ReactNode }
const sections = { official: 'Official', community: 'Community', mine: 'My puzzles' } as const
const owner = (frame: SessionFrame) =>
  frame.account.session.user !== null ? accountStorageKey(frame.account.session) : ''
const recoveryKey = (frame: SessionFrame, id: string) => owner(frame) + '.puzzle.' + id

// Each route gets its own request and result. Private keys and drafts never
// enter the official catalog's shared cache or the browser's history state.
function useResult<T>(online: boolean, load: () => Promise<T>) {
  const { t, diagnostic } = useLanguage()
  const [data, set] = useState<T>()
  const [attempt, retry] = useState(0)
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  useEffect(() => {
    if (!online || data !== undefined) return
    let current = true
    fail('')
    load().then(
      value => {
        if (current) set(value)
      },
      e => {
        if (current) fail(errorMessage(e))
      },
    )
    return () => {
      current = false
    }
  }, [online, attempt])
  const loading = (
    <div className="puzzleEmpty" role="status">
      {!online ? (
        t('Reconnecting to the game…')
      ) : error ? (
        <>
          <p>{diagnostic(error)}</p>
          <button onClick={() => retry(i => i + 1)}>{t('Try again')}</button>
        </>
      ) : (
        t('Loading…')
      )}
    </div>
  )
  return { data, set, loading }
}

function NewPuzzle({ frame, close }: { frame: SessionFrame; close: () => void }) {
  const { t, diagnostic, translate, names } = useLanguage()
  const art = useCardArt()
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  const [busy, wait] = useState(false)
  const examples = useMemo(() => [sample('runner', t, names), sample('corp', t, names)], [t, names])
  const file = useRef<HTMLInputElement>(null)
  const alert = useRef<HTMLParagraphElement>(null)
  useEffect(() => alert.current?.scrollIntoView({ block: 'nearest' }), [error])
  async function create(source: PublishedPuzzle | File) {
    wait(true)
    fail('')
    try {
      const draft = await (source instanceof File ? importDraft(source) : saveDraft(source))
      close()
      frame.nav.browsePuzzles({ section: 'edit', id: draft.id })
    } catch (e) {
      fail(errorMessage(e))
    } finally {
      wait(false)
    }
  }
  return (
    <Modal close={() => !busy && close()} label={t('New puzzle')}>
      <h2>{t('New puzzle')}</h2>
      <div className="puzzleStarters">
        <h3>{t('Empty board')}</h3>
        <div className="puzzleRow">
          {(['runner', 'corp'] as const).map(s => (
            <button key={s} disabled={pendingRequest(busy)} className={s} onClick={() => create(blank(s, t))}>
              <Icon name={s} />
              {t(sideName(s))}
            </button>
          ))}
        </div>
        <input
          hidden ref={file} type="file" accept=".json,application/json"
          onChange={e => {
            const selected = e.target.files?.[0]
            e.target.value = ''
            if (selected) void create(selected)
          }}
        />
        <button className="puzzleStarter" disabled={pendingRequest(busy)} onClick={() => file.current?.click()}>
          <Glyph name="folder" />
          <span>
            <strong>{t('Import JSON')}</strong>
            {t('Opens as a new private draft.')}
          </span>
          <Glyph name="arrow" />
        </button>
        {error && <p role="alert" ref={alert}>{diagnostic(error)}</p>}
        <h3>{t('Start from an example')}</h3>
        {examples.map(p => (
          <button key={p.side} disabled={pendingRequest(busy)} className={'puzzleStarter ' + p.side} onClick={() => create(p)}>
            <img src={art(cards[p.art].art)} alt="" />
            <span>
              <strong>
                <Glyph name={p.side} /> {p.title}
              </strong>
              {translate(puzzleGoalMessage(p))}
            </span>
            <Glyph name="arrow" />
          </button>
        ))}
      </div>
    </Modal>
  )
}

function EditPage({ frame, id }: { frame: SessionFrame; id: string }) {
  const { t } = useLanguage()
  const { data, loading } = useResult(frame.conn.online && !!frame.conn.user, () => getDraft(id))
  if (data) return <DraftEditor frame={frame} saved={data} storageKey={recoveryKey(frame, id)} />
  return (
    <Frame {...frame} title={t('Puzzle builder')} back={() => frame.nav.browsePuzzles({ section: 'mine' })}>
      {frame.conn.user ? (
        loading
      ) : (
        <main className="onlineGate">
          <SignInPrompt account={frame.account} reason="puzzles" />
        </main>
      )}
    </Frame>
  )
}

function Community({ frame, bar }: Panel) {
  const { t, diagnostic } = useLanguage()
  const { conn, nav } = frame
  const visit = nav.route.puzzles
  const { data, set, loading } = useResult(conn.online, async () => {
    const list = await communityPuzzles()
    return { list, more: list.length === communityPageSize }
  })
  const [busy, wait] = useState(false)
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  async function load() {
    if (!data) return
    wait(true)
    fail('')
    try {
      const page = await communityPuzzles(data.list.at(-1)?.id)
      const loaded = new Set(data.list.map(p => p.id))
      const added = page.filter(p => !loaded.has(p.id))
      set({ list: data.list.concat(added), more: page.length === communityPageSize && !!added.length })
    } catch (e) {
      fail(errorMessage(e))
    } finally {
      wait(false)
    }
  }
  const restoring = !!(data?.more && visit?.loaded && visit.loaded > data.list.length)
  useEffect(() => {
    if (restoring && conn.online && !busy && !error) void load()
  }, [restoring, conn.online, data, busy, error])
  if (!data || (restoring && !error))
    return (
      <main className="puzzleLibrary">
        <header>{bar}</header>
        {loading}
      </main>
    )
  const more = data.more && (
    <div className="puzzleMore" role="status">
      <span>{error ? diagnostic(error) : t('Filters apply to the {n} puzzles loaded.', { n: data.list.length })}</span>
      <button disabled={pendingRequest(busy || !conn.online)} onClick={load}>
        {t(busy ? 'Loading…' : 'Load more')}
      </button>
    </div>
  )
  return (
    <PuzzleLibrary
      community
      bar={bar}
      more={more}
      account={frame.account}
      puzzles={data.list}
      games={conn.lobby.games}
      play={(id, v) => nav.playPuzzle(id, { ...v, loaded: data.list.length })}
      visit={visit}
      offline={!conn.online || !conn.lobbyReady}
    />
  )
}

function Shared({ frame, bar, link }: Panel & { link: Extract<PuzzlePage, { section: 'play' }> }) {
  const { conn, nav } = frame
  const { data: p, loading } = useResult<CommunityPuzzle>(conn.online, () => sharedPuzzle(link.id, link.key))
  const { t, translate } = useLanguage()
  const art = useCardArt()
  return (
    <main className="puzzleLibrary">
      <header className="communityHead">
        {bar}
        <PuzzleLead title={t('Shared puzzle')} />
      </header>
      <section className="puzzleBrowse">
        {!p ? (
          loading
        ) : (
          <article className={'puzzleInvitation ' + p.side}>
            <img src={art(cards[p.art].art)} alt="" />
            <div>
              <div className="puzzleMeta">
                {t(sideName(p.side))} · {t(levels[p.difficulty - 1])} · {puzzleDuration(p, t)}
              </div>
              <h2 dir="auto">{p.title}</h2>
              <div className="puzzleByline">
                <Glyph name="account" /> <bdi>{p.author}</bdi>
              </div>
              <p>{translate(puzzleGoalMessage(p))}</p>
              <div className="puzzleRow">
                <button
                  disabled={pendingRequest(!conn.online || !conn.lobbyReady)}
                  className="primary"
                  onClick={() =>
                    nav.playPuzzle(p.id, { section: 'community', filters: allPuzzles, top: 0 }, link.key)
                  }
                >
                  {t(conn.lobby.games.some(g => g.puzzle === p.id && !openExpired(g) && !replayExpired(g))
                    ? 'Resume puzzle' : 'Play puzzle')}
                </button>
                <ShareLink id={p.id} accessKey={link.key} />
                {p.public && <PuzzleActivityButton id={p.id} title={p.title} account={frame.account} disabled={pendingRequest(!conn.online)} />}
              </div>
            </div>
          </article>
        )}
      </section>
    </main>
  )
}

function Mine({ frame, bar, create }: Panel & { create: () => void }) {
  const { nav, conn, account } = frame
  const { t, diagnostic, locale } = useLanguage()
  const art = useCardArt()
  const { data, set, loading } = useResult(conn.online && !!conn.user, drafts)
  const [sharing, share] = useState<DraftSummary>()
  const [deleting, ask] = useState<DraftSummary>()
  const [busy, wait] = useState(false)
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  const edit = (id: string) => nav.browsePuzzles({ section: 'edit', id })
  async function remove(row: DraftSummary) {
    wait(true)
    try {
      await deleteDraft(row)
      tab.set(recoveryKey(frame, row.id), null)
      set(list => list?.filter(d => d.id !== row.id))
      ask(undefined)
    } catch (e) {
      fail(errorMessage(e))
    } finally {
      wait(false)
    }
  }
  return (
    <main className="puzzleLibrary">
      <header className="communityHead">
        {bar}
        <PuzzleLead title={t('My puzzles')}>
          <p>{t('Drafts stay private until you publish.')}</p>
        </PuzzleLead>
      </header>
      <section className="puzzleBrowse">
        {!conn.user ? (
          <div className="puzzleEmpty">
            <SignInPrompt account={account} reason="puzzles" />
          </div>
        ) : !data ? (
          loading
        ) : !data.length ? (
          <div className="puzzleGrid puzzleDrafts">
            <button disabled={pendingRequest(!conn.online)} className="puzzleFirst" onClick={create} aria-haspopup="dialog">
              <Icon name="plus" />
              <strong>{t('Create your first puzzle')}</strong>
            </button>
          </div>
        ) : (
          <div className="puzzleGrid puzzleDrafts">
            {data.map(d => {
              const pub = d.publication
              const pending = !!tab.get(recoveryKey(frame, d.id))
              const date = new Date(d.updated).toLocaleDateString(locale, { month: 'short', day: 'numeric' })
              return (
                <article key={d.id} className={'puzzleDraft ' + d.side}>
                  <button onClick={() => edit(d.id)} disabled={pendingRequest(!conn.online)} className="puzzleEntry">
                    <span className="puzzleArt">
                      <img src={art(cards[d.art].art)} loading="lazy" alt="" />
                    </span>
                    <span className="puzzleCopy">
                      <span className="puzzleMeta">
                        <span>
                          <Glyph name={d.side} /> {t(sideName(d.side))}
                        </span>
                        <span className="draftEdit">
                          <Glyph name="edit" /> {t('Edit')}
                        </span>
                      </span>
                      <strong dir="auto">{d.title || t('Untitled puzzle')}</strong>
                      <span className="draftVisibility" data-visibility={pub?.visibility}>
                        <Glyph name={!pub ? 'folder' : pub.visibility === 'link' ? 'lock' : 'lobby'} />{' '}
                        {t(!pub ? 'Draft' : pub.visibility === 'link' ? 'Private link' : 'Public')}
                      </span>
                      {(pending || (pub && !pub.current)) && (
                        <span className="draftChanges">
                          {t(pending ? 'Unsaved changes' : 'Unpublished changes')}
                        </span>
                      )}
                    </span>
                  </button>
                  {pub?.visibility === 'public' &&
                    <PuzzleActivityButton id={pub.id} title={pub.current ? d.title : t('Published')}
                      account={account} disabled={pendingRequest(!conn.online)} />}
                  <div className="puzzleDraftActions">
                    <time dateTime={new Date(d.updated).toISOString()}>{date}</time>
                    {pub ? (
                      <>
                        <button
                          className="bare"
                          disabled={pendingRequest(!conn.online)}
                          onClick={() => share(d)}
                          aria-label={t('Share puzzle')}
                          title={t('Share puzzle')}
                        >
                          <Glyph name="share" /> <span>{t('Share puzzle')}</span>
                        </button>
                        <button
                          className="bare"
                          disabled={pendingRequest(!conn.online)}
                          aria-label={t('Play puzzle')}
                          title={t('Play puzzle')}
                          onClick={() =>
                            nav.playPuzzle(pub.id, { section: 'mine', filters: allPuzzles, top: 0 }, pub.key)
                          }
                        >
                          <Glyph name="play" />
                          <span>{t('Play puzzle')}</span>
                        </button>
                      </>
                    ) : (
                      <button
                        className="bare"
                        aria-label={t('Delete')}
                        title={t('Delete')}
                        disabled={pendingRequest(!conn.online)}
                        onClick={() => {
                          fail('')
                          ask(d)
                        }}
                      >
                        <Glyph name="delete" />
                        <span>{t('Delete')}</span>
                      </button>
                    )}
                  </div>
                </article>
              )
            })}
          </div>
        )}
      </section>
      {sharing && (
        <Publication
          draft={sharing}
          close={() => share(undefined)}
          updated={summary => {
            set(list => list?.map(row => (row.id === summary.id ? summary : row)))
            share(summary)
          }}
        />
      )}
      {deleting && (
        <Modal label={t('Delete draft?')} close={() => ask(undefined)}>
          <h2>{t('Delete draft?')}</h2>
          <p dir="auto">{deleting.title || t('Untitled puzzle')}</p>
          {error && <p role="alert">{diagnostic(error)}</p>}
          <div className="puzzleRow">
            <button onClick={() => ask(undefined)}>{t('Cancel')}</button>
            <button disabled={pendingRequest(busy)} onClick={() => remove(deleting)}>
              {t('Delete')}
            </button>
          </div>
        </Modal>
      )}
    </main>
  )
}

export function PuzzlePages({
  frame,
  page,
  official,
}: {
  frame: SessionFrame
  page?: PuzzlePage
  official?: PuzzleListing[]
}) {
  const { conn, nav } = frame
  const { t } = useLanguage()
  const [creating, create] = useState(false)
  useEffect(() => create(false), [page])
  if (page?.section === 'edit') return <EditPage key={owner(frame) + page.id} frame={frame} id={page.id} />
  const section = page?.section ?? 'official'
  const bar = (
    <div className="puzzleSections">
      <ChoiceGroup value={section} role="group" aria-label={t('Puzzles')}>
        {(['official', 'community', 'mine'] as const).map(s => (
          <button
            key={s}
            aria-pressed={section === s}
            onClick={() => nav.browsePuzzles(s === 'official' ? undefined : { section: s })}
          >
            <Glyph name={s === 'official' ? 'puzzles' : s === 'community' ? 'lobby' : 'folder'} /> {t(sections[s])}
          </button>
        ))}
      </ChoiceGroup>
      <button
        className="puzzleCreate"
        aria-haspopup="dialog"
        disabled={pendingRequest(!conn.online)}
        onClick={() => (conn.user ? create(true) : nav.browsePuzzles({ section: 'mine' }))}
        aria-label={t('New puzzle')}
        title={t('New puzzle')}
      >
        <Glyph name="plus" />
        <span>{t('New puzzle')}</span>
      </button>
    </div>
  )
  return (
    <Frame {...frame} title={t('Puzzles')} back={page ? () => nav.browsePuzzles() : undefined}>
      {!page ? (
        <PuzzleLibrary
          account={frame.account}
          puzzles={official!}
          visit={nav.route.puzzles}
          games={conn.lobby.games}
          play={nav.playPuzzle}
          offline={!conn.online || !conn.lobbyReady}
          bar={bar}
        />
      ) : page.section === 'mine' ? (
        <Mine key={owner(frame)} frame={frame} bar={bar} create={() => create(true)} />
      ) : page.section === 'play' ? (
        <Shared key={owner(frame) + ':' + page.id + ':' + (page.key ?? '')} frame={frame} bar={bar} link={page} />
      ) : (
        <Community frame={frame} bar={bar} />
      )}
      {creating && conn.user && <NewPuzzle frame={frame} close={() => create(false)} />}
    </Frame>
  )
}
