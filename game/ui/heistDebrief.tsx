import { catalogKey } from './i18n/messages.ts'
import { useEffect, useRef } from 'react'
import { useMotionPreferences } from './motionPreferences.tsx'
import { firstTrial } from '../heist/drafts.ts'
import { contactIds, network } from '../heist/contacts.ts'
import { unlocks } from '../heist/kits.ts'
import { nextLesson } from '../heist/lesson.ts'
import { contacts, currentSignature, jobName, maxSecurity, signatures, type Collection } from '../heist/model.ts'
import { divisionFor, opponent, planFor } from '../heist/plans.ts'
import { stockLevel } from '../heist/roster.ts'
import { winCondition } from '../outcomes.ts'
import type { Brief } from '../protocol.ts'
import { CardLink, HeistCard, useHeistText } from './heistCards.tsx'
import { NewFavors } from './heistContracts.tsx'
import { Network } from './heistRoute.tsx'
import { Recruitment } from './heistRunners.tsx'
import { levels } from './heistSymbols.ts'
import { identityName } from './shared.tsx'
import { LessonContent } from './table/LessonText.tsx'
import { Readout } from './table/Readout.tsx'

function HeistRecord({ m, games, before }: { m: Brief; games: Brief[]; before: Collection }) {
  const { t, cardName, list, names } = useHeistText()
  const h = m.heist!, { heistReveal, score } = m
  const plan = heistReveal && planFor({ ...h, dossier: heistReveal }, { t, names })
  const prior = games.filter(g => !g.heistAbandoned && g.winner && g.score && g.heist?.job === 'hq' && g.heist.attempt < h.attempt &&
    g.heist.security === h.security && g.heist.runner === h.runner && divisionFor(g.heist) === divisionFor(h))
    .sort((a, b) => b.heist!.attempt - a.heist!.attempt)[0]
  const missed = list([!h.dossier?.plan && t('HQ'), !h.dossier?.ice && t('R&D')].filter(v => v !== false))
  return <>
    <small>{h.division && before.opposition?.[h.division] === undefined ? t('New Corp file') + ' · ' + identityName(cardName(opponent(h).identity)) : t('Heist record')}</small>
    <h3>{m.winner === 'runner' ? t('Cleared security') + ' ' + levels[h.security - 1] : m.reason && t(catalogKey(m.reason))}</h3>
    {score && h.job === 'hq'
      ? <p>{t('Runner')} {score.runner} {t('· Corp')} {score.corp} {t('· Turn')} {score.turn}</p>
      : <p>{t(jobName(h))}{score && ' · ' + t('Turn') + ' ' + score.turn}</p>}
    {prior && h.job === 'hq' && score && <p>{t('Last finale in this matchup · You')} {prior.score!.runner} {t('/ Corp')} {prior.score!.corp} {t('· Turn')} {prior.score!.turn}</p>}
    {plan && heistReveal && <section>
      <div className="debriefIntel">
        <Readout className="heistTipLink" label={t('Corp plan') + ' · ' + t(plan.title)} help={plan.summary}>
          {t(plan.title)} · {t(plan.focus)}
        </Readout>
        <span><LessonContent>{t('Main ice ·') + ' ' + t(heistReveal.ice)}</LessonContent></span>
      </div>
      {missed && <p>{t('Unscouted ·')} {missed}</p>}
      <small>{t('Your starting equipment')}</small>
      <div className="heistLinks">{h.gear?.map(id => <CardLink key={id} id={id} />)}</div>
    </section>}
  </>
}

function pairedKit(id: string) {
  return signatures.find(other => other !== id && contacts[other] === contacts[id])
}

// A phone can open the debrief with every reward below the fold. Accent
// each one on first sight, without hiding anything before the player scrolls.
function useRewardReveal(picked?: string) {
  const progress = useRef<HTMLElement>(null)
  const { reduce } = useMotionPreferences()
  useEffect(() => {
    const panel = progress.current
    if (!panel || reduce) return
    const footer = panel.closest('main')?.querySelector('.heistActions')
    const inset = footer?.getBoundingClientRect().height ?? 0
    const observer = new IntersectionObserver(entries => {
      let delay = 0
      for (const { target, intersectionRatio } of entries) {
        if (intersectionRatio < .4) continue
        observer.unobserve(target)
        const row = target as HTMLElement
        row.style.setProperty('--reward-delay', delay + 'ms')
        row.dataset.revealed = ''
        delay = Math.min(delay + 95, 380)
      }
    }, { threshold: .4, rootMargin: '0px 0px -' + inset + 'px' })
    for (const row of panel.querySelectorAll('.newRunner, .heistRecruitment > .heistCard, .raidNewContact, .securityUnlock'))
      if (!row.hasAttribute('data-revealed')) observer.observe(row)
    return () => observer.disconnect()
  }, [picked, reduce])
  return progress
}

export function Debrief({ match, games, before, after, options, picked, choose }: {
  match: Brief; games: Brief[]; before: Collection; after: Collection
  options: string[]; picked?: string; choose: (id: string) => void
}) {
  const { t, kitName } = useHeistText()
  const h = match.heist!
  const lesson = nextLesson(match, t)
  const unlocked = unlocks.filter(step => step.count > stockLevel(before) && step.count <= stockLevel(after))
  const security = maxSecurity(after)
  const progress = useRewardReveal(picked)
  const canRecruit = options.some(id => before.unlocked.includes(pairedKit(id) ?? ''))
  return <>
    <section>
      {picked ? <>
        <h2>{t(options.length > 1 ? 'Keep one card for future heists' : 'New signature')}</h2>
        <div className="heistChoices" role="group" aria-label={t("Signature unlock")}>
          {options.map(id => {
            const other = pairedKit(id)
            const contact = contactIds.find(key => network[key].name === contacts[id])!
            const person = network[contact].person
            const old = !h.edition && h.loot.find(card => currentSignature(h, card) === id)
            const note = old && old !== id ? t('Replaces {card}', { card: kitName(old) })
              : other && before.unlocked.includes(other) ? t('Recruit {name}', { name: person }) : person + ' · 1/2 ' + t('signatures')
            return <HeistCard key={id} h={h} id={id} note={note} unlock={id}
              selected={id === picked} select={options.length > 1 ? () => choose(id) : undefined} />
          })}
        </div>
      </> : <>
        <h2>{t('No new loot to keep')}</h2>
        <p>{h.loot.some(id => !signatures.includes(currentSignature(h, id))) ? t('Trial kits expire here.') :
          h.loot.length ? t('You already own these signatures.') : t('Your crew and records carry over.')}</p>
      </>}
      {!h.edition && <p>{t('Your records carry over to the {kit} kit.', { kit: kitName(currentSignature(h, h.signature)) })}</p>}
      <details className="heistReport">
        <summary>{t('Heist report')}{h.job === 'hq' && match.score && ' · ' + t('You') + ' ' + match.score.runner + ' / ' + t('Corp') + ' ' + match.score.corp}</summary>
        <HeistRecord m={match} games={games} before={before} />
        {lesson && <div className="raidNewContact">
          {/* The finale deadline shares its name with the Lockdown operation subtype. */}
          <b><LessonContent namesOnly={winCondition(match) === 'lockdown'}>{lesson.title}</LessonContent></b>
          <span><LessonContent>{lesson.text}</LessonContent></span>
        </div>}
        {h.sites?.some(s => s.result) && <Network h={h} summary />}
      </details>
    </section>
    <aside ref={progress} className="heistUnlocks">
      <small>{t('Safehouse progress')}</small>
      <Recruitment before={before} after={after} runner={h.runner ?? 'criminal'} />
      {h.attempt === 1 && <div className="raidNewContact">
        <b>{t('Next heist')}</b><span>{t('Choose your Runner, entrance and six cards in your deck.')}</span>
      </div>}
      {h.attempt === firstTrial - 1 && <div className="raidNewContact">
        <b>{t('Mastery trials unlocked')}</b><span>{t('A raid win now offers site loot or a temporary kit.')}</span>
      </div>}
      {unlocked.map(step => <div className="raidNewContact" key={step.count}>
        <b>{step.count} {t('signatures') + ' · ' + t('Deck')}</b><span>{t(catalogKey(step.reward))}</span>
      </div>)}
      <NewFavors c={before} next={after} partner={canRecruit && picked ? pairedKit(picked) : undefined} />
      {security > maxSecurity(before) && <p className="securityUnlock"><b>{t('Security')} {levels[security - 1]} {t('unlocked.')}</b></p>}
      <p className="heistReset">{t('Credits, hardware and intel reset each heist.')}</p>
    </aside>
  </>
}
