import { cards } from '../catalog.ts'
import { useEffect, useRef } from 'react'
import { useMotionPreferences } from './motionPreferences.tsx'
import { firstTrial } from '../heist/drafts.ts'
import { unlocks } from '../heist/kits.ts'
import { nextLesson } from '../heist/lesson.ts'
import { contacts, currentSignature, jobNames, maxSecurity, signatures, type Collection } from '../heist/model.ts'
import { divisionFor, opponent, planFor } from '../heist/plans.ts'
import { stockLevel } from '../heist/roster.ts'
import type { Brief } from '../protocol.ts'
import { CardLink, HeistCard, title } from './heistCards.tsx'
import { NewFavors } from './heistContracts.tsx'
import { Network } from './heistRoute.tsx'
import { Recruitment } from './heistRunners.tsx'
import { levels } from './heistSymbols.ts'
import { identityName } from './shared.tsx'
import { Readout } from './table/Readout.tsx'

function HeistRecord({ m, games, before }: { m: Brief; games: Brief[]; before: Collection }) {
  const h = m.heist!, { heistReveal, score } = m
  const plan = heistReveal && planFor({ ...h, dossier: heistReveal })
  const prior = games.filter(g => !g.heistAbandoned && g.winner && g.score && g.heist?.job === 'hq' && g.heist.attempt < h.attempt &&
    g.heist.security === h.security && g.heist.runner === h.runner && divisionFor(g.heist) === divisionFor(h))
    .sort((a, b) => b.heist!.attempt - a.heist!.attempt)[0]
  const missed = [!h.dossier?.plan && 'HQ', !h.dossier?.ice && 'R&D'].filter(Boolean).join(' and ')
  return <>
    <small>{h.division && before.opposition?.[h.division] === undefined ? 'New Corp file · ' + identityName(cards[opponent(h).identity].title) : 'Heist record'}</small>
    <h3>{m.winner === 'runner' ? 'Cleared security ' + levels[h.security - 1] : m.reason}</h3>
    {score && h.job === 'hq'
      ? <p>Runner {score.runner} · Corp {score.corp} · Turn {score.turn}</p>
      : <p>{jobNames[h.job]}{score && ' · Turn ' + score.turn}</p>}
    {prior && h.job === 'hq' && score && <p>Last finale in this matchup · You {prior.score!.runner} / Corp {prior.score!.corp} · Turn {prior.score!.turn}</p>}
    {plan && heistReveal && <section>
      <div className="debriefIntel">
        <Readout className="heistTipLink" label={'Corp plan · ' + plan.title} help={plan.summary}>
          {plan.title} · {plan.focus}
        </Readout>
        <span>Main ice · {heistReveal.ice}</span>
      </div>
      {missed && <p>Unscouted · {missed}</p>}
      <small>Your starting equipment</small>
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
  const h = match.heist!
  const lesson = nextLesson(match)
  const unlocked = unlocks.filter(step => step.count > stockLevel(before) && step.count <= stockLevel(after))
  const security = maxSecurity(after)
  const progress = useRewardReveal(picked)
  const canRecruit = options.some(id => before.unlocked.includes(pairedKit(id) ?? ''))
  return <>
    <section>
      {picked ? <>
        <h2>{options.length > 1 ? 'Keep one card for future heists' : 'New starting kit'}</h2>
        <div className="heistChoices" role="group" aria-label="Signature unlock">
          {options.map(id => {
            const other = pairedKit(id)
            const old = !h.edition && h.loot.find(card => currentSignature(h, card) === id)
            const note = old && old !== id ? 'Replaces ' + title(old)
              : other && before.unlocked.includes(other) ? 'Recruit ' + contacts[id] : contacts[id] + ' · 1/2 kits'
            return <HeistCard key={id} h={h} id={id} note={note} unlock={id}
              selected={id === picked} select={options.length > 1 ? () => choose(id) : undefined} />
          })}
        </div>
      </> : <>
        <h2>No new loot to keep</h2>
        <p>{h.loot.some(id => !signatures.includes(currentSignature(h, id))) ? 'Trial kits expire here.' :
          h.loot.length ? 'All recovered kits are already in your collection.' : 'Your crew and records carry over.'}</p>
      </>}
      {!h.edition && <p>Your records carry over to the {title(currentSignature(h, h.signature))} kit.</p>}
      <details className="heistReport">
        <summary>Heist report{h.job === 'hq' && match.score && ' · You ' + match.score.runner + ' / Corp ' + match.score.corp}</summary>
        <HeistRecord m={match} games={games} before={before} />
        {lesson && <div className="raidNewContact"><b>{lesson.title}</b><span>{lesson.text}</span></div>}
        {h.sites?.some(s => s.result) && <Network h={h} summary />}
      </details>
    </section>
    <aside ref={progress} className="heistUnlocks">
      <small>Safehouse progress</small>
      <Recruitment before={before} after={after} runner={h.runner ?? 'criminal'} />
      {h.attempt === 1 && <div className="raidNewContact">
        <b>Next heist</b><span>Runner selection, starting sites and the six-card sideboard are now open.</span>
      </div>}
      {h.attempt === firstTrial - 1 && <div className="raidNewContact">
        <b>Mastery trials unlocked</b><span>A raid win now offers site loot or a temporary kit.</span>
      </div>}
      {unlocked.map(step => <div className="raidNewContact" key={step.count}>
        <b>{step.count} signatures · Sideboard</b><span>{step.reward}</span>
      </div>)}
      <NewFavors c={before} next={after} partner={canRecruit && picked ? pairedKit(picked) : undefined} />
      {security > maxSecurity(before) && <p className="securityUnlock"><b>Security {levels[security - 1]} unlocked.</b></p>}
      <p className="heistReset">Credits, hardware and intel reset each heist.</p>
    </aside>
  </>
}
