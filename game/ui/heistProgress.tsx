import { identityName } from './cards/names.ts'
import { catalogKey } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { cards } from '../catalog.ts'
import { runnerFor } from '../heist/kits.ts'
import { heistEdition, ended, isPerfect, raidCount, souvenirs, type Collection, type Heist } from '../heist/model.ts'
import { hasRoutes, nextChoices, routePosition } from '../heist/routes.ts'
import type { Brief } from '../protocol.ts'
import { CityScene } from './art/CityScene.tsx'
import { useCardArt } from './cards/artwork.ts'
import { goals, useHeistText } from './heistCards.tsx'
import { currentMission, missionName } from './heistContracts.tsx'
import { Glyph } from './icons.tsx'

export function debrief(m: Brief) {
  if (isPerfect(m)) return 'Perfect heist'
  if (m.heist?.job === 'hq') return m.winner === 'runner' ? 'Heist complete' : 'Heist failed'
  if (ended(m)) return 'Heist ended'
  return m.winner === 'runner' ? (m.heist?.bonus ? 'Bonus secured' : 'Job complete') : 'Job lost'
}

export function HeistPath({ h, winner }: { h: Heist; winner?: Brief['winner'] }) {
  const { t } = useLanguage()
  const raids = raidCount(h)
  const steps = [...Array.from({ length: raids }, (_, i) => t('Raid') + ' ' + (i + 1)), t('Finale')]
  return <ol className="heistPath" aria-label={t('Heist route')}>
    {steps.map((label, i) => {
      const current = h.stage === i + 1
      const past = h.stage > i + 1 || (winner && current)
      const lost = current ? winner === 'corp' :
        hasRoutes(h) && h.sites?.some(s => s.result === 'lost' && routePosition(h, s).stage === i + 1)
      return <li key={label} aria-current={!winner && current ? 'step' : undefined}
        aria-label={past ? label + ' ' + t(lost ? 'lost' : 'complete') : undefined}
        data-past={past || undefined} data-loss={lost || undefined}>
        <span><Glyph name={lost ? 'close' : past ? 'check' : i === raids ? 'diamond' : 'outlineDiamond'} /></span>{label}
      </li>
    })}
  </ol>
}

function NextStep({ match, c }: { match: Brief; c: Collection }) {
  const { t, kitName, list } = useHeistText()
  const h = match.heist!
  const { site, name, goal } = currentMission(h)
  if (ended(match)) {
    const keep = souvenirs(c, h)
    return <>
      <h2>{t(match.winner === 'runner' ? 'You beat the Corp' : 'Heist over')}</h2>
      <p>{keep.length ? t('New starting kit') + ' · ' + (keep.length === 1 ? kitName(keep[0]) : t('Choose one of {n}', { n: keep.length }))
        : t('Your debrief is ready.')}</p>
    </>
  }
  if (!match.winner) return <>
    <h2>{t(catalogKey(name))}</h2>
    <p>{t(catalogKey(site ? goal : goals.hq))}</p>
    {match.score && <small>{t('Turn')} {match.score.turn} {t('· You')} {match.score.runner} {t('· Corp')} {match.score.corp}</small>}
  </>
  const finale = h.stage === raidCount(h)
  const draft = match.winner === 'runner' && site?.trial
  const options = !finale && site && nextChoices(h).map(site => t(missionName(site)))
  return <>
    <h2>{t(catalogKey(name))} {t(match.winner === 'runner' ? 'complete' : 'lost')}</h2>
    <p>{draft ? t('Choose between {card} and a trial kit.', { card: kitName(site.loot) }) + ' ' :
      match.winner === 'corp' ? t('The heist continues without this loot.') + ' ' : site ? t('{card} joins your deck.', { card: kitName(site.loot) }) + ' ' : ''}
      {finale ? t('The finale starts with two free installs.') : options && options.length ?
        t('Next') + ' · ' + list(options, 'disjunction') : t('Prepare for the next raid.')}
    </p>
  </>
}

export function SafehouseBrief({ match, next, c }: { match?: Brief; next?: Heist; c: Collection }) {
  const { t, kitName, cardName, runnerName } = useHeistText()
  const kit = runnerFor(match?.heist ?? { edition: heistEdition, runner: 'criminal' })
  const art = useCardArt()
  return <section className="safeBrief" aria-label={t("Heist overview")}>
    <div className="safeView">
      <CityScene district="safehouse" attempt={match?.heist?.attempt ?? 1} />
      <div className="safeIdentity">
        <span style={{ backgroundImage: 'url(' + art(cards[kit.identity].art) + ')' }} />
        <div><small>{t(match?.heist ? 'Your Runner' : 'Your first Runner')}</small>
          <h2>{match?.heist ? runnerName(kit) + ' · ' + kitName(match.heist.signature) : identityName(cardName(kit.identity))}</h2>
        </div>
      </div>
    </div>
    <div className="safePlan">
      {match && next ? <>
        <HeistPath h={next} winner={ended(match) ? match.winner : undefined} />
        <NextStep match={match} c={c} />
      </> : <>
        <small>{t('First stop · Warehouse')}</small>
        <h2>{t('Three raids, one finale')}</h2>
        <ol className="safeSteps">
          <li><Glyph name="target" /><span><b>{t('Raid wins')}</b> {t('add loot to your deck. A lost raid still advances the route.')}</span></li>
          <li><Glyph name="hq" /><span><b>{t('Finale')}</b> {t('· First to 7 agenda points wins.')}</span></li>
          <li><Glyph name="heist" /><span><b>{t('Keep one new loot card')}</b> {t('for future heists.')}</span></li>
        </ol>
      </>}
    </div>
  </section>
}
