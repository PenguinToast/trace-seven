import { cards } from '../catalog.ts'
import { runnerFor } from '../heist/kits.ts'
import { heistEdition, ended, isPerfect, jobNames, raid, raidCount, souvenirs, type Collection, type Heist } from '../heist/model.ts'
import { hasRoutes, nextChoices, routePosition } from '../heist/routes.ts'
import type { Brief } from '../protocol.ts'
import { CityScene } from './art/CityScene.tsx'
import { useCardArt } from './cards/artwork.ts'
import { goals, title } from './heistCards.tsx'
import { missionGoal, missionName } from './heistContracts.tsx'
import { Glyph } from './icons.tsx'

export function debrief(m: Brief) {
  if (isPerfect(m)) return 'Perfect heist'
  if (m.heist?.job === 'hq') return m.winner === 'runner' ? 'Heist complete' : 'Heist failed'
  if (ended(m)) return 'Heist ended'
  return m.winner === 'runner' ? (m.heist?.bonus ? 'Bonus secured' : 'Job complete') : 'Job lost'
}

export function HeistPath({ h, winner }: { h: Heist; winner?: Brief['winner'] }) {
  const raids = raidCount(h)
  const steps = [...Array.from({ length: raids }, (_, i) => 'Raid ' + (i + 1)), 'Finale']
  return <ol className="heistPath" aria-label="Heist route">
    {steps.map((label, i) => {
      const current = h.stage === i + 1
      const past = h.stage > i + 1 || (winner && current)
      const lost = current ? winner === 'corp' :
        hasRoutes(h) && h.sites?.some(s => s.result === 'lost' && routePosition(h, s).stage === i + 1)
      return <li key={label} aria-current={!winner && current ? 'step' : undefined}
        aria-label={past ? label + (lost ? ' lost' : ' complete') : undefined}
        data-past={past || undefined} data-loss={lost || undefined}>
        <span><Glyph name={lost ? 'close' : past ? 'check' : i === raids ? 'diamond' : 'outlineDiamond'} /></span>{label}
      </li>
    })}
  </ol>
}

function NextStep({ match, c }: { match: Brief; c: Collection }) {
  const h = match.heist!
  const site = raid(h)
  if (ended(match)) {
    const keep = souvenirs(c, h)
    return <>
      <h2>{match.winner === 'runner' ? 'You beat the Corp' : 'Heist over'}</h2>
      <p>{keep.length ? 'New starting kit · ' + (keep.length === 1 ? title(keep[0]) : 'Choose one of ' + keep.length)
        : 'Your debrief is ready.'}</p>
    </>
  }
  if (!match.winner) return <>
    <h2>{site ? missionName(site) : jobNames[h.job]}</h2>
    <p>{site ? missionGoal(site) : goals.hq}</p>
    {match.score && <small>Turn {match.score.turn} · You {match.score.runner} · Corp {match.score.corp}</small>}
  </>
  const finale = h.stage === raidCount(h)
  const draft = match.winner === 'runner' && site?.trial
  const options = !finale && site && nextChoices(h).map(missionName)
  return <>
    <h2>{site ? missionName(site) : jobNames[h.job]} {match.winner === 'runner' ? 'complete' : 'lost'}</h2>
    <p>{draft ? 'Choose between ' + title(site.loot) + ' and a trial kit. ' :
      match.winner === 'corp' ? 'The heist continues without this loot. ' : site ? title(site.loot) + ' joins your deck. ' : ''}
      {finale ? 'The finale starts with two free installs.' : options && options.length ?
        'Next · ' + options.join(' or ') : 'Prepare for the next raid.'}
    </p>
  </>
}

export function SafehouseBrief({ match, next, c }: { match?: Brief; next?: Heist; c: Collection }) {
  const kit = runnerFor(match?.heist ?? { edition: heistEdition, runner: 'criminal' })
  const art = useCardArt()
  return <section className="safeBrief" aria-label="Heist overview">
    <div className="safeView">
      <CityScene district="safehouse" attempt={match?.heist?.attempt ?? 1} />
      <div className="safeIdentity">
        <span style={{ backgroundImage: 'url(' + art(cards[kit.identity].art) + ')' }} />
        <div><small>{match?.heist ? 'Your Runner' : 'Your first Runner'}</small>
          <h2>{match?.heist ? kit.title + ' · ' + title(match.heist.signature) : 'Zahya Sadeghi'}</h2>
        </div>
      </div>
    </div>
    <div className="safePlan">
      {match && next ? <>
        <HeistPath h={next} winner={ended(match) ? match.winner : undefined} />
        <NextStep match={match} c={c} />
      </> : <>
        <small>First stop · Warehouse</small>
        <h2>Three raids, one finale</h2>
        <ol className="safeSteps">
          <li><Glyph name="target" /><span><b>Raid wins</b> add loot to your deck. A lost raid still advances the route.</span></li>
          <li><Glyph name="hq" /><span><b>Finale</b> · First to 7 agenda points wins.</span></li>
          <li><Glyph name="heist" /><span><b>Keep one new loot card</b> for future heists.</span></li>
        </ol>
      </>}
    </div>
  </section>
}
