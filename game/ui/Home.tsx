import { jobNames, raidCount } from '../heist/model.ts'
import { retiredChapter, type Brief } from '../protocol.ts'
import type { SessionFrame } from './Frame.tsx'
import { HomeScreenTip } from './HomeScreenTip.tsx'
import { heistNext } from './heist.tsx'
import { Glyph, Icon } from './icons.tsx'
import { destinations, matchTitle } from './navigation.ts'
import { two } from './shared.tsx'

const modes = ['heist', 'practice', 'puzzles', 'lobby'] as const
const tools = ['deck', 'archive'] as const

export function Home({ frame, heist }: { frame: SessionFrame; heist?: Brief }) {
  const { account: { session }, profile, nav: { games, go, open, watch } } = frame
  const { save } = profile
  const ongoing = games.find(g => !g.winner && g.id !== heist?.id && !retiredChapter(g))
  const guest = session.user === null
  const canRegister = guest && session.registration !== false &&
    !!(session.googleLogin || session.emailVerification || session.verifiedEmail || session.emailSignupOrigin)
  const descriptions = {
    heist: !heist?.heist ? 'Three raids & a finale' : heist.winner
      ? heistNext(heist, profile.heist) : jobNames[heist.heist.job] + ' · ' + heist.heist.stage + '/' + (raidCount(heist.heist) + 1),
    practice: 'Face the AI',
    puzzles: 'Solve in one turn',
    lobby: guest ? 'Sign in to play' : 'Play or watch online',
  }

  return <main className="home">
    {frame.conn.online && !frame.nav.popup && !profile.conflicts.length &&
      <HomeScreenTip guestGames={guest && games.length > 0} canRegister={canRegister} />}
    <section className="lead">
      <h1>SECOND<br /> <em>SHIFT</em></h1>
      <p>The voice that saved your partner sounds exactly like yours.<br /> You weren’t on the call.</p>
      <div className="homeStart">
        <button className="primary" onClick={() => go('camp')}>
          {save.phase === 'end' ? 'Campaign journal'
            : save.number === 1 && !save.line && save.phase === 'opening' ? 'Begin campaign'
            : 'Continue · ' + two(save.number)}
          <Icon name="arrow" />
        </button>
        <button className="learnLink" aria-label="Learn to play" aria-haspopup="dialog" onClick={() => open('learn')}>
          {!games.some(g => g.winner === g.side) && <span>New? Start here</span>}
          Learn to play
        </button>
      </div>
      <div className="homeResume">
        {ongoing && <button className="bare resume" onClick={() => watch(ongoing.id)}>
          <Glyph name="play" /><span>Resume {matchTitle(ongoing)}</span>
        </button>}
      </div>
    </section>
    <section className="homeModes" aria-label="More ways to play">
      {modes.map(mode => {
        const pending = mode === 'heist' ? heist : undefined
        const title = destinations[mode]
        return <button key={mode} className="homeMode" data-pending={!!pending || undefined}
          onClick={() => go(mode === 'heist' ? 'safehouse' : mode)}
          aria-label={title} aria-describedby={'mode-' + mode}>
          <Icon name={mode} />
          <span>{title}<span id={'mode-' + mode}>{descriptions[mode]}</span></span>
          <Glyph name="arrow" />
        </button>
      })}
    </section>
    <footer className="homeTools">
      {tools.map(tool => <button key={tool} className="bare" onClick={() => go(tool)}>
        <Icon name={tool} />{destinations[tool]}
      </button>)}
      {guest && <p className="guestProgress">
        Guest games expire 30 days after your last move.
        {canRegister && ' Create an account to keep your progress.'}
      </p>}
    </footer>
  </main>
}
