import { useCardArt, type Artwork } from './cards/artwork.ts'
import { useRef, useState } from 'react'
import { handoff } from './heistMotion.ts'
import { cards } from '../catalog.ts'
import type { Collection, RunnerKey } from '../heist/model.ts'
import { availableRunners, defeated, factionOf, factions, mastery, masteryGoal, raidWins, requirement, runnerIds, teams, type Faction } from '../heist/roster.ts'
import { corps, factionKeys } from '../heist/plans.ts'
import { runnerKitFor } from '../heist/kits.ts'
import { factions as names } from './deckPicker.tsx'
import { Modal } from './shared.tsx'
import { CardLink, HeistCard, title } from './heistCards.tsx'
import { Glyph } from './icons.tsx'
import './heistRunners.css'

const difficulty = ['Starter', 'Intermediate', 'Advanced', 'Expert']
export const runnerName = (id: RunnerKey) => runnerKitFor(id).title

export function masteryRequirement(c: Collection, id: RunnerKey) {
  const beaten = factionKeys.find(key => c.records?.[id + '/' + key])
  return beaten ? 'Win a finale as ' + runnerName(id) + ' against a faction other than ' + corps[beaten].name + '.' :
    'Win finales against two different Corp factions as ' + runnerName(id) + '.'
}

function portrait(art: Artwork, id: RunnerKey) {
  return { backgroundImage: 'url(' + art(cards[runnerKitFor(id).identity].art) + ')' }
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
  const selectedPortrait = useRef<HTMLButtonElement>(null)
  const art = useCardArt()
  const [f, showTeam] = useState(factionOf(current))
  const [picks, inspect] = useState<Partial<Record<Faction, RunnerKey>>>({ [f]: current })
  const pick = picks[f] ?? teams[f][0]
  const available = availableRunners(c)
  const kit = runnerKitFor(pick)
  const ready = available.includes(pick)
  const reward = mastery[pick], wins = defeated(c, pick), earned = wins >= masteryGoal
  return <Modal wide label="Runners" close={close}>
    <section className="runnerRoster" data-team={f}>
      <h2>Runners <small>{available.length}/{runnerIds.length} recruited</small></h2>
      <div className="runnerTeams" role="group" aria-label="Factions">
        {factions.map(team => <button key={team} data-team={team} aria-pressed={team === f}
          onClick={() => showTeam(team)}>
          {names[team]} <span>{teams[team].filter(id => available.includes(id)).length}/{teams[team].length}</span>
        </button>)}
      </div>
      <div className="runnerFiles" role="group" aria-label={names[f] + ' Runners'}>
        {teams[f].map((id, i) => {
          const locked = !available.includes(id)
          const selected = !planning && id === current
          return <button key={id} ref={id === pick ? selectedPortrait : undefined}
            aria-pressed={id === pick} aria-current={selected || undefined} data-locked={locked || undefined}
            aria-label={runnerName(id) + (locked ? ' · Locked' : '')} aria-description={difficulty[i]}
            onClick={() => inspect({ ...picks, [f]: id })}>
            <span className="runnerPortrait" style={portrait(art, id)} />
            {locked ? <Glyph name="lock" /> : selected && <Glyph name="check" />}
            <strong>{runnerName(id)}</strong>
            <span className="runnerLevel">{difficulty[i]}</span>
          </button>
        })}
      </div>
      <div className="runnerDossier" key={pick} aria-live="polite">
        <section>
          <small>{kit.name}<span> · {difficulty[teams[f].findIndex(id => id === pick)]}</span></small>
          <div className="runnerIdentity"><CardLink id={kit.identity} /><Glyph name="info" /></div>
          <p>{kit.summary}</p>
          <HeistCard id={kit.engine!} preview note={c.attempts ? '2× in deck · 1 optional support' : '2× in deck'} />
        </section>
        <section>
          <small>{names[f]} mastery <span>{earned ? <><Glyph name="check" /> Unlocked</> : wins + '/' + masteryGoal + ' factions'}</span></small>
          <HeistCard id={reward} unlock={reward} />
          <p>{earned ? 'Any ' + names[f] + ' Runner can start with this signature.' : masteryRequirement(c, pick)}</p>
        </section>
      </div>
      <footer>
        {!ready ? <div className="recruitGoals">
          <strong><Glyph name="lock" /> Recruit {kit.title}</strong>
          <div>{recruitment(c, pick).map(goal => <span key={goal}>{goal}</span>)}</div>
        </div> : <>
          {!planning && <span><Glyph name="check" /> {!c.attempts ? 'Zahya leads your first heist.' :
            choose ? runnerName(current) + ' selected' : runnerName(current) + ' leads this heist through the finale.'}</span>}
          {choose && (planning || pick !== current) &&
            <button className="primary" onClick={() => {
              handoff(selectedPortrait.current, art(cards[kit.identity].art), 'runner')
              choose(pick)
              close()
            }}>
              {planning ? 'Plan as ' : 'Choose '}{kit.title} <Glyph name="arrow" /></button>}
        </>}
      </footer>
    </section>
  </Modal>
}

export function Recruitment({ before, after, runner }: { before: Collection; after: Collection; runner: RunnerKey }) {
  const art = useCardArt()
  const roster = availableRunners(after)
  const recruits = roster.filter(id => !availableRunners(before).includes(id))
  const f = factionOf(runner), name = names[f]
  const next = teams[f].find(id => !roster.includes(id))
  const wins = defeated(after, runner), gained = wins > defeated(before, runner)
  return <div className="heistRecruitment">
    {recruits.map(id => <div className="newRunner" key={id} data-team={factionOf(id)}>
      <div className="runnerPortrait" style={portrait(art, id)} />
      <div><small>Recruited · {names[factionOf(id)]}</small>
        <strong>{runnerName(id)}</strong><span>{runnerKitFor(id).summary}</span></div>
    </div>)}
    {gained && wins === masteryGoal && <HeistCard id={mastery[runner]} unlock={mastery[runner]}
      note={name + ' mastery · New signature'} />}
    {gained && wins < masteryGoal && <span>{runnerName(runner)} beat {wins}/{masteryGoal} Corp factions for {title(mastery[runner])}.</span>}
    {next && <span>Recruit {runnerName(next)} · {recruitment(after, next).join(' · ')}</span>}
  </div>
}
