import { catalogKey } from './i18n/messages.ts'
import { opaque } from '../engine/messageFormat.ts'
import { pending } from './disabled.ts'
import type { Language } from './i18n/translator.ts'
import { useLanguage } from './i18n/language.tsx'
import { Component, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { reportBrowserError } from './browserErrors.ts'
import { english } from '../engine/messages.ts'
import { LessonContent, LessonText } from './table/LessonText.tsx'
import { cards } from '../catalog.ts'
import { gameTips } from '../gameTips.ts'
import { jobName, raidCount } from '../heist/model.ts'
import { usePuzzleCatalog } from './puzzleCatalog.ts'
import { playerName, rival, type Brief } from '../protocol.ts'
import { puzzleGoalMessage } from '../puzzles/messages.ts'
import { getChapter } from '../story/index.ts'
import { course } from '../story/course.ts'
import type { SessionFrame } from './Frame.tsx'
import { DiscordLink } from './DiscordLink.tsx'
import { HomeBackdrop } from './HomeBackdrop.tsx'
import { Connecting } from './entryPages.ts'
import { HomeScreenTip } from './HomeScreenTip.tsx'
import { skillName } from './deckPicker.tsx'
import { heistNext } from './heist.tsx'
import { homeActivity, homeMode, homeModes, type Activity, type HomeMode } from './homeActivity.ts'
import { homeArt, type HomeScene } from './art/sources.ts'
import { Glyph, Icon } from './icons.tsx'
import { destinations, matchTitle } from './navigation.ts'
import { sideName } from './playerName.ts'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { nextPuzzle, puzzleDuration, puzzleTitle } from './puzzleLibrary.ts'
import { identityName, two } from './shared.tsx'
import { AccountStorage, useStored } from './storage.ts'

const labels = { ...destinations, camp: 'Campaign' } as const
type Action = { label: string; run: () => void; connected?: boolean }
type Spotlight = {
  title: ReactNode
  subtitle?: string
  description: ReactNode
  action: Action
  more?: Action
  resuming?: Brief
}

function opponents(game: Brief, card: Language['card'], t: Language['t']) {
  const own = cards[game.identities?.[game.side] ?? '']
  const other = cards[game.identities?.[rival(game.side)] ?? '']
  return own && other ? t('{player} vs. {opponent}', {
    player: identityName(card(own).title), opponent: identityName(card(other).title),
  }) : undefined
}

function score(game: Brief, t: Language['t']) {
  const s = game.score
  return !s?.turn ? t('Opening hands') : t('Turn') + ' ' + s.turn + ' · ' + s[game.side] + '–' + s[rival(game.side)]
}

function useSpotlight(mode: HomeScene, frame: SessionFrame, activity: Activity, heist?: Brief): Spotlight {
  const language = useLanguage()
  const { card, t } = language
  const { nav, profile, conn } = frame
  const { online, skirmish, campaign, started, lesson, learning, completed } = activity
  const resume = (game: Brief, label: string): Action => ({ label, run: () => nav.watch(game.id), connected: true })
  const lessons = { label: 'Learn to play', run: () => nav.open('learn') }
  const recent = activity.puzzles.find(g => g.puzzle && (!g.solved || !isCommunityPuzzle(g.puzzle)))
  const { puzzles } = usePuzzleCatalog(conn.online && mode === 'puzzles', recent?.puzzle)
  switch (mode) {
    case 'welcome': {
      if (lesson && (learning || completed)) return {
        title: 'Learn to play',
        subtitle: t('Lesson') + ' ' + (course.indexOf(lesson) + 1) + ' · ' + t(catalogKey(lesson.name)),
        description: <LessonText>{lesson.learns}</LessonText>,
        action: { label: learning ? 'Resume lesson' : 'Start lesson', run: () => nav.startLesson(lesson), connected: true },
        more: { ...lessons, label: 'All lessons' },
      }
      const [before, run, after] = t('Your first *run*').split('*')
      return {
        title: <>{before}<em>{run}</em>{after}</>,
        description: <LessonText>Steal agendas as the Runner. Then switch sides and protect them with ice as the Corp.</LessonText>,
        action: lessons,
      }
    }
    case 'practice': {
      const setup = { label: 'Set up game', run: () => nav.go('practice') }
      if (!skirmish) return {
        title: 'Skirmish', description: t('Choose your deck, side and difficulty to play against the AI.'),
        action: setup,
      }
      const seat = t(sideName(skirmish.side)) + ' · ' + t(skillName(skirmish.level ?? 1)) + ' ' + t('AI')
      return {
        title: 'Skirmish', subtitle: opponents(skirmish, card, t),
        description: skirmish.winner ? seat : seat + ' · ' + score(skirmish, t),
        action: skirmish.winner
          ? { label: 'Rematch', run: () => nav.soloRematch(skirmish), connected: true } : resume(skirmish, 'Resume game'),
        more: { ...setup, label: skirmish.winner ? 'Change decks' : 'New game' },
        resuming: skirmish.winner ? undefined : skirmish,
      }
    }
    case 'lobby': {
      const opponent = online?.opponent && playerName(online.opponent)
      const lobby = { label: conn.user ? 'Open lobby' : 'Sign in to play', run: () => nav.go('lobby') }
      return {
        title: 'Multiplayer', subtitle: opponent && t('Playing against {player}', { player: opaque(opponent) }),
        description: online ? t(sideName(online.side)) + ' · ' + score(online, t) : t('Host a table, join a friend or watch a live game.'),
        action: online ? resume(online, 'Rejoin game') : lobby, more: online ? lobby : undefined, resuming: online,
      }
    }
    case 'camp': {
      const { save } = profile
      const journal = save.phase === 'end'
      const story = { label: journal ? 'Campaign journal' : started ? 'Continue story' : 'Begin campaign', run: () => nav.go('camp') }
      return {
        title: t('Second Shift') === 'Second Shift' ? <>Second <em>Shift</em></> : t('Second Shift'),
        subtitle: started && !journal ? t('Chapter') + ' ' + two(save.number) + ' · ' + t(catalogKey(getChapter(save.number, save.flags).title)) : undefined,
        description: campaign ? t(sideName(campaign.side)) + ' · ' + score(campaign, t) : journal ? t('Revisit the choices you made across São Paulo.')
          : started ? t('Follow the trail of a stolen voice through São Paulo.') : t('The voice that saved your partner sounds exactly like yours. You weren’t on the call.'),
        action: campaign ? resume(campaign, 'Resume game') : story,
        more: campaign ? { ...story, label: 'Briefing' } : undefined, resuming: campaign,
      }
    }
    case 'heist': {
      const h = heist?.heist
      const live = heist && !heist.winner ? heist : undefined
      const stage = h && (h.job === 'hq' ? t('Finale') : t('Raid {n} of {total}', {
        n: h.stage,
        total: raidCount(h),
      }))
      const label = heist ? heistNext(heist, profile.heist, t) : 'Plan a heist'
      return {
        title: 'Heist',
        subtitle: h && t('Heist') + ' ' + two(h.attempt) + ' · ' + stage + ' · ' + t(jobName(h)),
        description: live ? score(live, t) : heist ? t(catalogKey(heist.reason ?? 'Your crew is ready for the next step.'))
          : t('Raid three sites, build your rig with stolen gear, then take on the Corp at headquarters.'),
        action: live ? resume(live, 'Resume heist') : { label, run: () => nav.go('heist') },
        more: { label: 'Safehouse', run: () => nav.go('safehouse') }, resuming: live,
      }
    }
    case 'puzzles': {
      const browse = { label: 'All puzzles', run: () => nav.go('puzzles') }
      if (!puzzles?.length) return { title: 'Puzzles', description: t('Plan your turns. Unlimited retries.'), action: browse }
      const games = activity.puzzles
      const last = puzzles.find(p => p.id === recent?.puzzle)
      const retry = last && !games.some(g => g.puzzle === last.id && g.solved)
      const next = !last ? puzzles[0] : retry ? last : nextPuzzle(puzzles, last.id, games)
      const goal = next && puzzleGoalMessage(next)
      const label = !retry ? last ? 'Next puzzle' : 'Play puzzle' : recent?.winner ? 'Try again' : 'Resume puzzle'
      return {
        title: 'Puzzles',
        subtitle: next && puzzleTitle(next, t) + ' · ' + t(sideName(next.side)) + ' · ' + puzzleDuration(next, t),
        description: goal ? <LessonContent source={english(goal)}>{language.parts(goal)}</LessonContent>
          : t('Every puzzle solved. Try a different way to win.'),
        action: next ? { label, run: () => nav.solo({ puzzle: next.id }), connected: true } : browse,
        more: next ? browse : undefined,
      }
    }
  }
}

function MultiplayerTip({ frame, description }: { frame: SessionFrame; description: ReactNode }) {
  const { t } = useLanguage()
  const { conn, nav, profile: { conflicts, saveTip, seenTips } } = frame
  const [shown, show] = useState(false)
  const ready = conn.online && conn.lobbyReady && !nav.popup && !conflicts.length
  useEffect(() => {
    if (!ready || seenTips.includes('discord')) return
    // Wait for any Home Screen guide to open. A background tab or a
    // dialog covering the spotlight should never consume the invitation.
    function offer() {
      if (document.hidden || document.querySelector('dialog[open]')) return
      void saveTip('discord').then(first => { if (first) show(true) }).catch(() => {})
    }
    const next = requestAnimationFrame(offer)
    document.addEventListener('visibilitychange', offer)
    document.addEventListener('close', offer, true)
    return () => {
      cancelAnimationFrame(next)
      document.removeEventListener('visibilitychange', offer)
      document.removeEventListener('close', offer, true)
    }
  }, [ready, saveTip, seenTips])
  if (!shown) return <p>{description}</p>
  const dismiss = () => show(false)
  return <p className="homeDiscordTip" data-tip="discord">
    <span><span>{t(gameTips.discord.message)}</span><DiscordLink onClick={dismiss} /></span>
    <button className="bare" data-dismiss-tip aria-label={t('Close')} onClick={dismiss}><Icon name="close" /></button>
  </p>
}

function ReturnToGame({ game, frame }: { game: Brief; frame: SessionFrame }) {
  const { t } = useLanguage()
  const mode = homeMode(game)
  const opponent = game.opponent && playerName(game.opponent)
  return <button className="homeReturn" disabled={pending(!frame.conn.online)} onClick={() => frame.nav.watch(game.id)}>
    <Glyph name="play" />
    <span key={game.id}><b>{t(game.room ? 'Rejoin' : 'Resume')} {mode ? t(labels[mode]) : matchTitle(game)}</b>
      {/* Never insert before translated text. Give the live score its own
          element so updates also replace any wrappers around its text. */}
      <span key={opponent}>{opponent && <><bdi>{opponent}</bdi> · </>}<span>{score(game, t)}</span></span>
    </span>
    <Glyph name="arrow" />
  </button>
}

// A browser tool can move a node between renders. Rebuild only Home's DOM,
// keeping its state, the connection and any dialogs outside the repair.
class HomeRecovery extends Component<{ children: ReactNode; retry: string }> {
  state = { broken: false }
  private retryAfter = 0

  static getDerivedStateFromError(error: unknown) {
    if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error
    return { broken: true }
  }

  componentDidCatch(error: Error) {
    reportBrowserError(error, 'react')
    // A tool that rewrites every new tree must not start a remount loop.
    const now = performance.now()
    if (now < this.retryAfter) return
    this.retryAfter = now + 5000
    this.setState({ broken: false })
  }

  render() {
    if (!this.state.broken) return this.props.children
    return <main className="onlineGate" role="alert">
      <button onClick={() => this.setState({ broken: false })}>{this.props.retry}</button>
    </main>
  }
}

export function Home({ frame, heist, selected, selectMode }: {
  frame: SessionFrame; heist?: Brief; selected?: HomeMode; selectMode: (mode: HomeMode) => void
}) {
  const { t } = useLanguage()
  const { account: { session }, profile, conn, nav } = frame
  const guest = session.user === null
  const canRegister = guest && session.registration !== false &&
    !!(session.googleLogin || session.emailVerification)
  const scope = useContext(AccountStorage) ?? 'guest'
  const [saved, star] = useStored<HomeMode | null>(scope + '.homeFavorite', null)
  const [skip, skipIntro] = useStored(scope + '.skipIntro', false)
  const favorite = saved && homeModes.includes(saved) ? saved : undefined
  const [backward, reverse] = useState(false)
  const start = useRef<HTMLButtonElement>(null)
  const activity = useMemo(() => homeActivity(conn.lobby.games, profile.save, profile.heist.attempts, heist),
    [conn.lobby.games, profile.save, profile.heist.attempts, heist])
  const { lastMode, lesson, resume, completed } = activity
  const mode = selected ?? favorite ?? lastMode ?? (skip || !lesson ? 'practice' : 'welcome')
  function select(next: HomeMode) {
    reverse(mode !== 'welcome' && homeModes.indexOf(next) < homeModes.indexOf(mode))
    selectMode(next)
  }
  const waiting = !conn.lobbyReady && !selected
  const focus = useSpotlight(mode, frame, activity, heist)
  const first = mode === 'welcome'
  const pinned = favorite === mode
  const showResume = resume && resume.id !== focus.resuming?.id
  const more = focus.more ?? (first ? {
    label: 'I know the game', run: () => { skipIntro(true); select('practice') },
  } : undefined)
  return <HomeRecovery retry={t('Try again')}><main className="home">
    {conn.online && conn.lobbyReady && conn.lobby.games.length > 0 && !activity.online && !nav.popup && !profile.conflicts.length &&
      <HomeScreenTip guestGames={guest} canRegister={canRegister} />}
    {!waiting && <HomeBackdrop mode={mode} backward={backward} />}
    <section className="homeFocus" id="spotlight" aria-label={t('Spotlight')} aria-busy={waiting} aria-live="polite">
      {waiting && <Connecting t={t} online={conn.online} />}
      {showResume && <ReturnToGame game={resume} frame={frame} />}
      {!waiting && <div className="spotlight" key={mode} data-backward={backward}>
        {first ? <small className="homeIntro">{t(completed || activity.learning ? 'Continue learning' : 'New to Netrunner?')}</small> :
          <button className="bare homeStar" aria-pressed={pinned} aria-label={t('Favorite') + ' ' + t(labels[mode])}
            onClick={() => { select(mode); star(pinned ? null : mode) }}>
            <Glyph name="star" />{t(pinned ? 'Favorite' : 'Make favorite')}
          </button>}
        <div className="homeMessage">
          <h1>{typeof focus.title === 'string' ? t(catalogKey(focus.title)) : focus.title}</h1>
          {focus.subtitle && <strong>{focus.subtitle}</strong>}
          {mode === 'lobby' && !activity.online
            ? <MultiplayerTip frame={frame} description={focus.description} />
            : <p>{focus.description}</p>}
        </div>
        <div className="homeStart">
          <button ref={start} className="primary" disabled={pending(focus.action.connected && !conn.online)} onClick={focus.action.run}>
            {t(catalogKey(focus.action.label))}<Icon name="arrow" />
          </button>
          {more && <button onClick={more.run}>{t(catalogKey(more.label))}</button>}
        </div>
      </div>}
    </section>
    <section className="homeModes" aria-label={t('Game modes')}>
      {homeModes.map((id, i) =>
        <button key={id} className="homeMode" aria-label={t(labels[id])} aria-controls="spotlight" aria-pressed={!waiting && mode === id}
          onKeyDown={e => {
            if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return
            const n = homeModes.length
            const next = e.key === 'ArrowRight' ? (i + 1) % n : e.key === 'ArrowLeft' ? (i + n - 1) % n
              : e.key === 'Home' ? 0 : e.key === 'End' ? n - 1 : undefined
            if (next === undefined) return
            e.preventDefault()
            e.currentTarget.parentElement!.querySelectorAll('button')[next].focus()
            select(homeModes[next])
          }}
          onClick={e => {
            select(id)
            // The newly revealed action is earlier in the tab order.
            if (!e.detail) requestAnimationFrame(() => start.current?.focus())
          }}>
          <img alt="" src={homeArt[id].tile} />
          <span>{t(labels[id])}</span>
          {id === favorite && <Glyph name="star" />}
        </button>)}
    </section>
    <footer className="homeTools">
      <button className="bare workshopLink" onClick={() => nav.go('deck')}><Icon name="deck" />{t('Deck workshop')}</button>
      <button className="bare" onClick={() => nav.go('archive')}><Icon name="archive" />{t('Match history')}</button>
      {!first && <button className="bare learnLink" aria-haspopup="dialog" onClick={() => nav.open('learn')}>
        <Icon name="guide" />{t('Learn to play')}
      </button>}
      {conn.admin && <button className="bare adminLink" onClick={() => nav.go('admin')}>
        <Icon name="lock" />{t('Admin')}
      </button>}
      {guest && <p className="guestProgress"><span data-nosnippet>
        {t('Guest games expire after a period of inactivity.')}
        {canRegister && ' ' + t('Create an account to keep your progress.')}
      </span></p>}
    </footer>
  </main></HomeRecovery>
}
