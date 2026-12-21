import { cardLabel } from './cards/names.ts'
import { catalogKey } from './i18n/messages.ts'
import { pending, type NativeDisabled, visibleLimit } from './disabled.ts'
import { DisabledButton } from './DisabledButton.tsx'
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type Ref, type ReactNode } from 'react'
import { useLanguage } from './i18n/language.tsx'
import { cards } from '../catalog.ts'
import { winCondition, winMessage } from '../outcomes.ts'
import { matchErrors, reopenExpired, type Brief, type ReplayResponse, type Snapshot } from '../protocol.ts'
import { puzzleGoalMessage, puzzleIntelRow } from '../puzzles/messages.ts'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { openingSide, puzzleTurn } from '../puzzles/types.ts'
import type { PuzzleListing } from '../puzzles/listing.ts'
import { PuzzleHand } from './art/PuzzleHand.tsx'
import { SceneFrame } from './art/SceneFrame.tsx'
import { homeArt } from './art/sources.ts'
import { useCardArt } from './cards/artwork.ts'
import { cardMentions, messageMentions } from './cards/cardMentions.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { rpc } from './client.ts'
import { Glyph, Icon } from './icons.tsx'
import { clampPage, Pagination } from './Pagination.tsx'
import { sideName } from './playerName.ts'
import type { SessionControl } from './profile.ts'
import { PuzzleActivityButton, usePuzzleSummaries } from './PuzzleActivity.tsx'
import {
  allPuzzles, dailyThree, dayMs, goals, levels, matchingPuzzles, puzzleDuration, puzzleFailure, puzzlePageSize,
  puzzleProgress, puzzleTitle, statuses, utcDay,
  type Filters, type PuzzleVisit,
} from './puzzleLibrary.ts'
import { Select } from './Select.tsx'
import { Details, Modal, two } from './shared.tsx'
import { openReplay, replayOptions, type ReplayFile } from './table/replayFile.ts'
import { ReplayProblem } from './ReleaseNotes.tsx'
import './puzzles.css'

export function usePuzzleDay(active = true) {
  const [day, change] = useState(() => utcDay())
  useEffect(() => {
    if (!active) return
    const refresh = () => change(utcDay())
    const timer = setTimeout(refresh, (day + 1) * dayMs - Date.now() + 50)
    document.addEventListener('visibilitychange', refresh)
    return () => {
      clearTimeout(timer)
      document.removeEventListener('visibilitychange', refresh)
    }
  }, [day, active])
  return day
}

function Level({ p }: { p: PuzzleListing }) {
  const { t } = useLanguage()
  return <span className="puzzleLevel">
    <span aria-hidden="true">{[1, 2, 3, 4].map(n => <i key={n} data-lit={n <= p.difficulty} />)}</span>
    {t(levels[p.difficulty - 1])}
  </span>
}

function TurnBadge({ p }: { p: PuzzleListing }) {
  const { t } = useLanguage()
  return <span className="puzzleTurns">{puzzleDuration(p, t)}</span>
}

export function PuzzleLead({title, children}: {title:string; children?:ReactNode}) {
  return <div className="puzzleLead">
    <div className="puzzleScene">
      <SceneFrame src={homeArt.puzzles.painting} preview={homeArt.puzzles.tile}><PuzzleHand /></SceneFrame>
    </div>
    <h1>{title}</h1>
    {children}
  </div>
}

export function PuzzleLibrary({ account, puzzles, games, play, offline, visit, bar, more, community }: {
  account: SessionControl
  bar?: ReactNode
  more?: ReactNode
  community?: boolean
  puzzles: PuzzleListing[]
  games: Brief[]
  visit?: PuzzleVisit
  play: (id: string, visit: PuzzleVisit) => void
  offline: boolean
}) {
  const cardArt = useCardArt()
  const language = useLanguage()
  const { t, locale } = language
  const date = useMemo(() => new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric', timeZone: 'UTC' }), [locale])
  const day = usePuzzleDay()
  const daily = community ? [] : dailyThree(puzzles, day)
  const [filters, filter] = useState({ ...allPuzzles, ...visit?.filters })
  const [requested, request] = useState(visit?.page ?? 0)
  const progress = puzzleProgress(games, day)
  const entries = matchingPuzzles(puzzles, filters, progress, language)
  const page = clampPage(requested, entries.length, puzzlePageSize)
  const start = page * puzzlePageSize
  const visible = entries.slice(start, start + puzzlePageSize)
  const summary = usePuzzleSummaries(offline ? [] : visible.map(p => p.id))
  const filtered = !!(filters.side || filters.level || filters.goal || filters.status || filters.query)
  const total = puzzles.filter(p => progress.done.has(p.id)).length
  const count = daily.filter(p => progress.today.has(p.id)).length
  const browse = useRef<HTMLElement>(null)
  const opener = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (!offline && requested !== page) request(page)
  }, [offline, requested, page])
  function set(next: Filters) {
    filter(next)
    request(0)
  }
  function select(next: number) {
    request(next)
    requestAnimationFrame(() => {
      const summary = browse.current?.querySelector<HTMLButtonElement>('.pageSummary')
      summary?.focus({ preventScroll: true })
      summary?.scrollIntoView({ block: 'start' })
    })
  }
  const controls = <Pagination label={t("Puzzle pages")} total={entries.length} page={page}
    size={puzzlePageSize} select={select} />
  // If solving the puzzle removes it from the filtered list, the next
  // entry takes its place. At the end, use the last remaining entry.
  const slot = visit?.daily === undefined ? visit?.slot : undefined
  const index = typeof slot === 'number' ? Math.min(slot, entries.length - 1) : undefined
  function open(p: PuzzleListing, slot: number | 'shuffle', daily?: number) {
    play(p.id, { section: community ? 'community' : undefined, filters, page, top: browse.current?.scrollTop || window.scrollY, daily, slot })
  }
  function shuffle() {
    const unsolved = entries.filter(p => !progress.done.has(p.id))
    const pool = unsolved.length ? unsolved : entries
    open(pool[Math.floor(Math.random() * pool.length)], 'shuffle')
  }
  // The parent resets page scroll on navigation. Restore the library once
  // the player's progress has arrived and the filtered list has its height.
  const restored = useRef(false)
  useEffect(() => {
    if (!visit || offline || restored.current) return
    const frame = requestAnimationFrame(() => {
      const list = browse.current
      if (list && list.scrollHeight > list.clientHeight) list.scrollTop = visit.top
      else window.scrollTo(0, visit.top)
      // Rotation can change the number of columns while the board is open.
      opener.current?.focus({ preventScroll: true })
      opener.current?.scrollIntoView({ block: 'nearest' })
      restored.current = true
    })
    return () => cancelAnimationFrame(frame)
  }, [visit, offline])
  return <main className="puzzleLibrary">
    <header className={community ? 'communityHead' : undefined}>
      {bar}
      <PuzzleLead title={t(community ? 'Community' : 'Puzzles')}>
        <p>{t(community ? 'Puzzles published by players.' : 'Plan your turns. Unlimited retries.')}</p>
        {puzzles.length > 0 && <div className="puzzleTotal">
          <span><b>{total}</b> / {puzzles.length} {t('solved')}</span>
          <span aria-hidden="true"><i style={{ transform: 'scaleX(' + total / puzzles.length + ')' }} /></span>
        </div>}
      </PuzzleLead>
      {!community && <section className="puzzleDaily" aria-label={t("Daily three")}>
        <header>
          <h2>{t('Daily three')}</h2>
          <small>{date.format(day * dayMs)} {t('UTC')}</small>
          <strong>{count === 3 ? <><Glyph name="check" /> {t('Complete')}</> : count + ' / 3'}</strong>
        </header>
        {daily.map((p, i) => {
          const done = progress.today.has(p.id)
          return <button key={p.id} className={p.side} disabled={pending(offline)} onClick={() => open(p, i, day)}
            ref={visit?.daily !== undefined && visit.slot === i ? opener : undefined}>
            <span className="dailyNode" data-done={done} aria-label={done ? t('Solved today') : undefined}>
              {done ? <Glyph name="check" /> : two(i + 1)}
            </span>
            <Icon name={p.side} /><span className="puzzleSideName">{t(sideName(p.side))}</span>
            <strong>{t(catalogKey(p.title))} {(p.turns ?? 1) > 1 && <TurnBadge p={p} />}</strong>
            <Level p={p} />
            <Glyph name="chevron" />
          </button>
        })}
      </section>}
    </header>
    <section ref={browse} className="puzzleBrowse" aria-label={t("Puzzle library")}>
      {!!puzzles.length && <div className="puzzleTools">
        <ChoiceGroup value={filters.side} role="group" aria-label={t("Puzzle side")}>
          {(['', 'runner', 'corp'] as const).map(side => {
            const group = side ? puzzles.filter(p => p.side === side) : puzzles
            return <button key={side} className={side} aria-pressed={filters.side === side}
              onClick={() => set({ ...filters, side })}>
              {side && <Glyph name={side} />}{t(side ? sideName(side) : 'All')}
              <span>{side ? group.filter(p => progress.done.has(p.id)).length + '/' : ''}{group.length}</span>
            </button>
          })}
        </ChoiceGroup>
        <div className="puzzleFind">
          <Glyph name="search" />
          <input type="search" aria-label={t(community ? "Puzzle, player or card" : "Find a puzzle or card")}
            placeholder={t(community ? "Puzzle, player or card" : "Puzzle or card name")}
            value={filters.query} onChange={e => set({ ...filters, query: e.target.value })} />
        </div>
        <div className="puzzleFilters">
          <Select aria-label={t("Difficulty")} value={filters.level} onChange={e => set({ ...filters, level: +e.target.value })}>
            <option value={0}>{t('All levels')}</option>
            {levels.map((level, i) => <option key={level} value={i + 1}>{t(level)}</option>)}
          </Select>
          <Select aria-label={t("Goal")} value={filters.goal} onChange={e => set({ ...filters, goal: e.target.value as Filters['goal'] })}>
            <option value="">{t('All goals')}</option>
            {Object.entries(goals).map(([kind, label]) => <option key={kind} value={kind}>{t(catalogKey(label))}</option>)}
          </Select>
          <Select aria-label={t("Progress")} value={filters.status} onChange={e => set({ ...filters, status: e.target.value as Filters['status'] })}>
            <option value="">{t('Progress')}</option>
            {Object.entries(statuses).map(([id, label]) => <option key={id} value={id}>{t(label)}</option>)}
          </Select>
        </div>
        <button className="puzzleShuffle" onClick={shuffle} disabled={pending(offline) || visibleLimit(!entries.length, 'count')}
          ref={slot === 'shuffle' && entries.length ? opener : undefined}
          title={t("Play a random puzzle from this list, preferring unsolved ones")} aria-label={t("Surprise me")}><Glyph name="shuffle" /><span>{t('Surprise me')}</span></button>
      </div>}
      {more}
      {filtered && <div className="puzzleCount">
        <span role="status">{entries.length === 1 ? t('1 puzzle') : t('{n} puzzles', { n: entries.length })}</span>
        <button className="bare" onClick={() => set(allPuzzles)} ref={slot !== undefined && !entries.length ? opener : undefined}>
          {t('Clear filters')} <Glyph name="close" />
        </button>
      </div>}
      {!entries.length && <p className="puzzleEmpty">{t(puzzles.length ? 'No puzzles match. Try a different card or clear the filters.' : 'No public puzzles yet.')}</p>}
      {controls}
      <div className="puzzleGrid" key={[filters.side, filters.level, filters.goal, filters.status].join('/')}>
        {visible.map((p, offset) => {
          // A visit stores the position in the entire filtered library.
          const i = start + offset
          const status = progress.status(p)
          const title = puzzleTitle(p, t)
          return <article className={'puzzleCard ' + p.side} key={p.id}>
            <button className={'puzzleEntry ' + p.side} onClick={() => open(p, i)} disabled={pending(offline)}
              ref={index === i ? opener : undefined}>
              <span className="puzzleArt"><img alt="" loading="lazy" src={cardArt(cards[p.art].art)} /></span>
              <span className="puzzleCopy">
                <span className="puzzleMeta">
                  <span><Glyph name={p.side} /> {t(sideName(p.side))}</span>
                  <Level p={p} />
                </span>
                <strong dir="auto">{title}</strong>
                {'author' in p && typeof p.author === 'string' && <span className="puzzleByline"><Glyph name="account" /> <bdi>{p.author}</bdi></span>}
                <span>{language.translate(puzzleGoalMessage(p))}</span>
                <span className="puzzleCost">
                  {(p.turns ?? 1) > 1 || openingSide(p) !== p.side ? <TurnBadge p={p} /> :
                    <span><Glyph name="click" /> {language.quantity(p.clicks, 'click')}</span>}
                  {status !== 'new' && <b>{status === 'solved' ? <Glyph name="check" /> : null}
                    {t(status === 'live' ? 'Resume' : statuses[status])}</b>}
                  <Glyph name="arrow" />
                </span>
              </span>
            </button>
            <PuzzleActivityButton id={p.id} title={title} account={account} disabled={pending(offline)} summary={summary} />
          </article>
        })}
      </div>
      {controls}
      {games.some(g => g.puzzle && g.guestExpiresAt) && <p className="puzzleExpiry">{t('Unfinished guest puzzles expire after 7 days without a move. Completed attempts and solves expire from your library after 30 days. They still count in public stats.')}</p>}
    </section>
  </main>
}

export type PuzzleControls = {
  position: PuzzleListing
  account?: SessionControl
  next?: () => void
  library: () => void
  review: () => void
  stats?: () => void
  statsButton: Ref<HTMLButtonElement>
  demonstrate?: (file: ReplayFile) => void
  hintsButton: Ref<HTMLButtonElement>
  revealed: number
  reveal: (hints: number) => void
  daily?: { index: number; count: number; previous: boolean }
  complete: boolean
}

export function PuzzleDesk({ puzzle, snap, disabled, press, log }: {
  puzzle: PuzzleControls
  snap: Snapshot
  disabled: NativeDisabled
  log: () => void
  press: (key: string) => void
}) {
  const { position: p, library, next, review, daily, revealed, reveal } = puzzle
  const language = useLanguage()
  const { t, card, names } = language
  const { brief: b, view } = snap
  const won = b.winner === b.side
  const closed = reopenExpired(b)
  const [open, setOpen] = useState(false)
  const [loading, load] = useState(false)
  const [error, report] = useState<Error>()
  const request = useRef(0)
  const notes = useRef<HTMLDivElement>(null)
  const alert = useRef<HTMLParagraphElement>(null)
  useLayoutEffect(() => { alert.current?.scrollIntoView({ block: 'nearest' }) }, [error])
  useLayoutEffect(() => {
    if (open) notes.current?.lastElementChild?.scrollIntoView({ block: 'nearest' })
  }, [open, revealed, won])
  useEffect(() => () => { request.current++ }, [])
  function close() {
    request.current++
    setOpen(false)
    load(false)
    report(undefined)
  }
  async function demonstrate() {
    const serial = ++request.current
    load(true)
    report(undefined)
    try {
      const file = await openReplay(await rpc<ReplayResponse>('puzzleSolution', { match: b.id, ...replayOptions }))
      if (serial === request.current) puzzle.demonstrate?.(file)
    } catch (e) {
      if (serial === request.current) {
        load(false)
        report(e as Error)
      }
    }
  }
  const [info, inspect] = useState('')
  const authored = !puzzle.demonstrate || isCommunityPuzzle(p.id)
  const title = authored ? p.title : t(catalogKey(p.title))
  const activity = puzzle.account && (!isCommunityPuzzle(p.id) || ('public' in p && p.public === true))
    ? <PuzzleActivityButton id={p.id} title={title} account={puzzle.account} disabled={disabled} /> : null
  const mention = useMemo(() => {
    const render = cardMentions(p.cards, inspect, language, authored)
    return (text: string) => authored ? render(text) : render(names(t(catalogKey(text))))
  }, [p, authored, language, names, t])
  const intel = useMemo(() => {
    const rows = p.intel.map(puzzleIntelRow).filter(row => typeof row !== 'string' || row.trim())
    if (!rows.length) return
    return <><small>{t('Starting position')}</small>{rows.map((row, i) =>
      <span className="puzzleFact" key={i}>{typeof row === 'string' ? mention(row) : <>
        <b>{language.translate(row.label)}</b> · {messageMentions(row.value, inspect, language)}
      </>}</span>)}</>
  }, [p, language, mention, t])
  const hints = p.hints.filter(h => h.trim())
  const insight = won && p.insight.trim() ? mention(p.insight) : undefined
  // The recorder has no demonstration yet. Keep the goal accessible when
  // the compact board hides the inline goal during a break.
  const guidance = !won && hints.length ? 'Hints' : puzzle.demonstrate || insight ? 'Solution' : intel ? 'Starting position' : 'Goal'
  const condition = winCondition(view)
  const fail = puzzleFailure(p, condition)
  const turns = p.turns ?? 1
  const showTurn = turns > 1 || openingSide(p) !== p.side
  const turn = puzzleTurn(view, p.side)
  const last = turn === turns
  const deadline = t('Meet the goal by the end of your last turn. Architect plays between your turns.')
  const plans = p.plans && (isCommunityPuzzle(p.id)
    ? t('Architect can respond differently as you play. If several replies apply, restarting can change the choice.')
    : t('Architect adapts to your opening. If plans tie, restarting can change the reply.'))
  const goal = <strong>
    {showTurn && !b.winner && <span className="puzzleTurns" data-last={last || undefined} title={deadline} aria-live="polite">
      {view.active !== p.side ? t('Opponent’s turn') :
        last ? t('Final turn') + ' · ' + turn + '/' + turns : t('Turn {n} of {total}', { n: turn, total: turns })}
    </span>} {messageMentions(puzzleGoalMessage(p), inspect, language)}{' '}
    {view.puzzleCount !== undefined && 'count' in p.target && p.target.count && <span className="puzzleProgress" aria-live="polite">
      {Math.min(view.puzzleCount, p.target.count)}/{p.target.count}
    </span>}
  </strong>
  const restart = () => {
    reveal(0)
    press('reset-puzzle')
  }
  return (
    <section className={'puzzleDesk' + (b.winner ? ' finished' : '')} data-solved={won && !daily?.previous || undefined} aria-label={t('Puzzle goal')}>
      <div className="puzzleScope"><Icon name="puzzles" /> {daily ? t('Daily three') + ' · ' + daily.index + '/3' : b.winner || showTurn ? title : t('This turn')}</div>
      {b.winner && (
        <div className="puzzleResult">
          <h2 role="status">{daily?.previous ? t('Solved before today') : won
            ? <><Glyph name="check" /> {t(daily?.count === 3 ? 'Daily three complete' : 'Puzzle solved')}</> : t(fail)}</h2>
          <button className="bare compactLog" aria-label={t('Match log')} title={t('Match log')} aria-haspopup="dialog" onClick={log}>
            <Icon name="log" />
          </button>
        </div>
      )}
      {b.winner && !won && condition && condition !== 'turnEnded' && condition !== 'flatline' && condition !== 'concession' &&
        <p>{condition !== 'wrongGoal' && t(b.winner === 'draw' ? 'Game drawn' : b.winner === 'corp' ? 'Corp wins' : 'Runner wins') + ' · '}{language.translate(winMessage(condition))}</p>}
      {goal}
      {plans && <p>{plans}</p>}
      {daily?.previous ? <p>{t('Restart to solve it again for today’s three. Your library credit stays.')}</p>
        : insight ? <p>{insight}</p> : !b.winner && intel && <p className="puzzleIntel">{intel}</p>}
      <div className="puzzleActions">
        <button ref={puzzle.hintsButton} aria-haspopup="dialog" onClick={() => setOpen(true)} data-goal-only={guidance === 'Goal' || undefined}>
          {!won && intel && guidance !== 'Starting position' && <span className="compactIntel">{t('Intel &')} </span>}
          {t(guidance)}
        </button>
        {closed ? <DisabledButton label={t('Step back')} reason={t(matchErrors.reopenExpired)}>{t('Step back')}</DisabledButton> :
          <button disabled={disabled || visibleLimit(!snap.undo, 'position')} onClick={() => press('undo')}>{t('Step back')}</button>}
        <button disabled={disabled || visibleLimit(!closed && !(snap.step ?? snap.undo), 'position')} onClick={restart} className={b.winner && (!won || daily?.previous) ? 'primary' : ''}>{t('Restart')}</button>
      </div>
      {b.winner && puzzle.demonstrate && (
        <div className="puzzleAfter">
          {won && !daily?.previous && next && <button className="primary" disabled={disabled} onClick={next}>{t(daily ? 'Next daily puzzle' : 'Next puzzle')} <Icon name="arrow" /></button>}
          {puzzle.stats && <button ref={puzzle.statsButton} disabled={disabled} onClick={puzzle.stats} aria-haspopup="dialog">{t('Your stats')}</button>}
          {activity}
          <button disabled={disabled} onClick={review}>{t('Review moves')}</button>
          <button onClick={library}>{t(won && puzzle.complete ? 'All puzzles solved' : 'All puzzles')}</button>
        </div>
      )}
      {info && (
        <Modal close={() => inspect('')} wide label={cardLabel(card(cards[info]).title)}>
          <Details card={cards[info]} />
        </Modal>
      )}
      {open && (
        <Modal label={title} close={close}>
          <div className={'puzzleNotes ' + p.side}>
            <small>{daily && t('Daily three') + ' · ' + daily.index + '/3 · '}{t(sideName(p.side))} · {t(levels[p.difficulty - 1])}</small>
            <h2 dir="auto">{title}</h2>
            {goal}
            {showTurn && <p>{deadline}</p>}
            {plans && <p>{plans}</p>}
            {intel && <p>{intel}</p>}
            {(insight || (!won && hints.length > 0)) && <div ref={notes} aria-live="polite">
              {insight ? <section><p>{insight}</p></section> : hints.slice(0, revealed).map((h, i) => (
                <section key={i}><small>{t('Hint')} {i + 1}</small><p>{mention(h)}</p></section>
              ))}
            </div>}
            {!won && revealed < hints.length && (
              <div className="puzzleActions">
                <button onClick={() => reveal(revealed + 1)}>{t('Show hint')} {revealed + 1}</button>
              </div>
            )}
            {activity}
            <div className="puzzleActions puzzleWatch">
              {puzzle.demonstrate && <button onClick={demonstrate} disabled={pending(loading)}><Glyph name="play" /> {t(loading ? 'Loading…' : 'Watch solution')}</button>}
              <button onClick={close}>{t('Back to board')}</button>
            </div>
            {error && <p ref={alert} role="alert"><ReplayProblem error={error} /></p>}
          </div>
        </Modal>
      )}
    </section>
  )
}
