import { useCardArt } from './cards/artwork.ts'
import { useState } from 'react'
import { cards } from '../catalog.ts'
import type { Collection, RunnerKey } from '../heist/model.ts'
import { availableRunners, defeated, factionOf, factions, mastery, masteryGoal, raidWins, requirement, teams } from '../heist/roster.ts'
import { runnerKitFor } from '../heist/kits.ts'
import { factions as names } from './deckPicker.tsx'
import { identityName, Modal } from './shared.tsx'
import { CardLink, HeistCard, title } from './heistCards.tsx'
import { Glyph } from './icons.tsx'
import './heistRunners.css'

const styles = {
  criminal: 'Steal credits, bypass ice and chain runs on central servers.',
  anarch: 'Trash Corp cards, spread viruses and turn damage into opportunities.',
  shaper: 'Build a rig, move ice and install programs in the middle of a run.',
}
const difficulty = ['Starter', 'Intermediate', 'Advanced', 'Expert']
export const runnerName = (id: RunnerKey) => runnerKitFor(id).title
function usePortrait() {
  const art = useCardArt()
  return (id: RunnerKey) => ({ backgroundImage: 'url(' + art(cards[runnerKitFor(id).identity].art) + ')' })
}

function recruitment(c: Collection, id: RunnerKey) {
  const { attempts, raids, win, faction } = requirement(id)
  const count = raidWins(c, faction)
  const goals: string[] = []
  if (!raids && attempts > c.attempts) goals.push('Finish heist ' + attempts + ', win or lose')
  if (raids > count) goals.push(names[faction] + ' raids won · ' + count + '/' + raids)
  if (win && !defeated(c, win)) goals.push('Win a finale as ' + runnerName(win))
  return goals
}

// Browse a locked identity without changing a planned route or its loadout.
export function RunnerRoster({ c, current, choose, close, planning }: {
  c: Collection; current: RunnerKey; choose?: (r: RunnerKey) => void; close: () => void; planning?: boolean
}) {
  const portrait = usePortrait()
  const [pick, inspect] = useState(current)
  const available = availableRunners(c)
  const f = factionOf(pick), kit = runnerKitFor(pick)
  const ready = available.includes(pick)
  const reward = mastery[pick], wins = defeated(c, pick), earned = wins >= masteryGoal
  const name = identityName(cards[kit.identity].title)
  return <Modal wide label="Runners" close={close}>
    <section className="runnerRoster" data-team={f}>
      <h2>Runners <small>{available.length} of {factions.length * teams[f].length} recruited</small></h2>
      <div className="runnerTeams" role="group" aria-label="Factions">
        {factions.map(team => <button key={team} data-team={team} aria-pressed={team === f}
          onClick={() => inspect(team === factionOf(current) ? current : teams[team][0])}>
          {names[team]} <span>{teams[team].filter(id => available.includes(id)).length}/{teams[team].length}</span>
        </button>)}
      </div>
      <p>{styles[f]}</p>
      <div className="runnerFiles" role="group" aria-label={names[f] + ' Runners'}>
        {teams[f].map(id => {
          const locked = !available.includes(id)
          return <button key={id} aria-pressed={id === pick} data-locked={locked || undefined}
            aria-label={runnerName(id) + (locked ? ' · Locked' : '')} onClick={() => inspect(id)}>
            <span className="runnerPortrait" style={portrait(id)} />
            <span>{runnerName(id)} {locked ? <Glyph name="lock" /> : id === current && <Glyph name="check" />}</span>
          </button>
        })}
      </div>
      <div className="runnerDossier" key={pick} aria-live="polite">
        <section>
          <small>{kit.name} · {difficulty[teams[f].findIndex(id => id === pick)]}</small>
          <h3>{name}</h3>
          <p>{kit.summary}</p>
          <div className="heistLinks">
            <CardLink id={kit.identity} note="Identity" />
            <CardLink id={kit.engine!} note={c.attempts ? '2× in deck · 1 optional support' : '2× in deck'} />
          </div>
        </section>
        <section>
          <small>{names[f]} mastery · {earned ? 'Unlocked' : wins + '/' + masteryGoal + ' factions'}</small>
          <HeistCard id={reward} unlock={reward} />
          <p>{earned ? 'Any ' + names[f] + ' Runner can start with this signature.' :
            'Beat two different Corp factions as ' + kit.title + ' to unlock this signature for all ' + names[f] + ' Runners.'}</p>
        </section>
      </div>
      <footer>
        {!ready ? <div className="recruitGoals"><Glyph name="lock" />{recruitment(c, pick).map(goal => <span key={goal}>{goal}</span>)}</div>
          : choose && (planning || pick !== current) ?
            <button className="primary" onClick={() => { choose(pick); close() }}>
              {planning ? 'Plan as ' : 'Choose '}{kit.title} <Glyph name="arrow" /></button>
            : <span>{!c.attempts ? 'Zahya leads your first heist.' : !choose ? 'Your Runner stays with you through the finale.' : 'Selected for this heist'}</span>}
      </footer>
    </section>
  </Modal>
}

export function Recruitment({ before, after, runner }: { before: Collection; after: Collection; runner: RunnerKey }) {
  const portrait = usePortrait()
  const roster = availableRunners(after)
  const recruits = roster.filter(id => !availableRunners(before).includes(id))
  const f = factionOf(runner), name = names[f]
  const next = teams[f].find(id => !roster.includes(id))
  const wins = defeated(after, runner), gained = wins > defeated(before, runner)
  return <div className="heistRecruitment">
    {recruits.map(id => <div className="newRunner" key={id} data-team={factionOf(id)}>
      <div className="runnerPortrait" style={portrait(id)} />
      <div><small>Recruited · {names[factionOf(id)]}</small>
        <strong>{runnerName(id)}</strong><span>{runnerKitFor(id).summary}</span></div>
    </div>)}
    {gained && wins === masteryGoal && <HeistCard id={mastery[runner]} unlock={mastery[runner]}
      note={name + ' mastery · New signature'} />}
    {gained && wins < masteryGoal && <span>{runnerName(runner)} beat {wins}/{masteryGoal} Corp factions for {title(mastery[runner])}.</span>}
    {next && <span>Recruit {runnerName(next)} · {recruitment(after, next).join(' · ')}</span>}
  </div>
}
