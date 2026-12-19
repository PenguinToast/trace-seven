import { catalogKey } from './i18n/messages.ts'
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
import { CardLink, HeistCard, useHeistText, type HeistText } from './heistCards.tsx'
import { Glyph } from './icons.tsx'
import './heistRunners.css'

const difficulty = ['Starter', 'Intermediate', 'Advanced', 'Expert']

export function masteryRequirement(c: Collection, id: RunnerKey, { t, runnerName }: HeistText) {
  const beaten = factionKeys.find(key => c.records?.[id + '/' + key])
  return beaten ? t('Win a finale as {name} against a faction other than {faction}.', { name: runnerName(id), faction: t(catalogKey(corps[beaten].name)) }) :
    t('Win finales against two different Corp factions as {name}.', { name: runnerName(id) })
}

function portrait(art: Artwork, id: RunnerKey) {
  return { backgroundImage: 'url(' + art(cards[runnerKitFor(id).identity].art) + ')' }
}

function recruitment(c: Collection, id: RunnerKey, { t, runnerName }: HeistText) {
  const { attempts, raids, win, faction } = requirement(id)
  const count = raidWins(c, faction)
  const goals: string[] = []
  if (!raids && attempts > c.attempts) goals.push(t('Finish heist {n}, win or lose', { n: attempts }))
  if (raids > count) goals.push(t('{faction} raids won', { faction: t(names[faction]) }) + ' · ' + count + '/' + raids)
  if (win && !defeated(c, win)) goals.push(t('Win a finale as {name}', { name: runnerName(win) }))
  return goals
}

// Browse a locked identity without changing a planned route or its loadout.
export function RunnerRoster({ c, current, choose, close, planning }: {
  c: Collection; current: RunnerKey; choose?: (r: RunnerKey) => void; close: () => void; planning?: boolean
}) {
  const language = useHeistText()
  const { t, runnerName } = language
  const selectedPortrait = useRef<HTMLButtonElement>(null)
  const art = useCardArt()
  const [f, showTeam] = useState(factionOf(current))
  const [picks, inspect] = useState<Partial<Record<Faction, RunnerKey>>>({ [f]: current })
  const pick = picks[f] ?? teams[f][0]
  const available = availableRunners(c)
  const kit = runnerKitFor(pick)
  const ready = available.includes(pick)
  const reward = mastery[pick], wins = defeated(c, pick), earned = wins >= masteryGoal
  return <Modal wide label={t('Runners')} close={close}>
    <section className="runnerRoster" data-team={f}>
      <h2>{t('Runners')} <small>{available.length}/{runnerIds.length} {t('recruited')}</small></h2>
      <div className="runnerTeams" role="group" aria-label={t('Factions')}>
        {factions.map(team => <button key={team} data-team={team} aria-pressed={team === f}
          onClick={() => showTeam(team)}>
          {t(names[team])} <span>{teams[team].filter(id => available.includes(id)).length}/{teams[team].length}</span>
        </button>)}
      </div>
      <div className="runnerFiles" role="group" aria-label={t(names[f]) + ' ' + t('Runners')}>
        {teams[f].map((id, i) => {
          const locked = !available.includes(id)
          const selected = !planning && id === current
          return <button key={id} ref={id === pick ? selectedPortrait : undefined}
            aria-pressed={id === pick} aria-current={selected || undefined} data-locked={locked || undefined}
            aria-label={runnerName(id) + (locked ? ' · ' + t('Locked') : '')} aria-description={t(catalogKey(difficulty[i]))}
            onClick={() => inspect({ ...picks, [f]: id })}>
            <span className="runnerPortrait" style={portrait(art, id)} />
            {locked ? <Glyph name="lock" /> : selected && <Glyph name="check" />}
            <strong>{runnerName(id)}</strong>
            <span className="runnerLevel">{t(catalogKey(difficulty[i]))}</span>
          </button>
        })}
      </div>
      <div className="runnerDossier" key={pick} aria-live="polite">
        <section>
          <small>{t(catalogKey(kit.name))}<span> · {t(catalogKey(difficulty[teams[f].findIndex(id => id === pick)]))}</span></small>
          <div className="runnerIdentity"><CardLink id={kit.identity} /><Glyph name="info" /></div>
          <p>{t(catalogKey(kit.summary))}</p>
          <HeistCard id={kit.engine!} preview note={t(c.attempts ? '2× in deck · 1 optional support' : '2× in deck')} />
        </section>
        <section>
          <small>{t(names[f])} {t('mastery')} <span>{earned ? <><Glyph name="check" /> {t('Unlocked')}</> : wins + '/' + masteryGoal + ' ' + t('factions')}</span></small>
          <HeistCard id={reward} unlock={reward} />
          <p>{earned ? t('Any {faction} Runner can start with this signature.', { faction: t(names[f]) }) : masteryRequirement(c, pick, language)}</p>
        </section>
      </div>
      <footer>
        {!ready ? <div className="recruitGoals">
          <strong><Glyph name="lock" /> {t('Recruit')} {runnerName(pick)}</strong>
          <div>{recruitment(c, pick, language).map(goal => <span key={goal}>{goal}</span>)}</div>
        </div> : <>
          {!planning && <span><Glyph name="check" /> {!c.attempts ? language.names(t('Zahya leads your first heist.')) :
            choose ? t('{name} selected', { name: runnerName(current) }) : t('{name} leads this heist through the finale.', { name: runnerName(current) })}</span>}
          {choose && (planning || pick !== current) &&
            <button className="primary" onClick={() => {
              handoff(selectedPortrait.current, art(cards[kit.identity].art), 'runner')
              choose(pick)
              close()
            }}>
              {t(planning ? 'Plan as {name}' : 'Choose {name}', { name: runnerName(pick) })} <Glyph name="arrow" /></button>}
        </>}
      </footer>
    </section>
  </Modal>
}

export function Recruitment({ before, after, runner }: { before: Collection; after: Collection; runner: RunnerKey }) {
  const language = useHeistText()
  const { t, kitName, runnerName } = language
  const art = useCardArt()
  const roster = availableRunners(after)
  const recruits = roster.filter(id => !availableRunners(before).includes(id))
  const f = factionOf(runner), name = names[f]
  const next = teams[f].find(id => !roster.includes(id))
  const wins = defeated(after, runner), gained = wins > defeated(before, runner)
  return <div className="heistRecruitment">
    {recruits.map(id => <div className="newRunner" key={id} data-team={factionOf(id)}>
      <div className="runnerPortrait" style={portrait(art, id)} />
      <div><small>{t('Recruited ·')} {t(names[factionOf(id)])}</small>
        <strong>{runnerName(id)}</strong><span>{t(catalogKey(runnerKitFor(id).summary))}</span></div>
    </div>)}
    {gained && wins === masteryGoal && <HeistCard id={mastery[runner]} unlock={mastery[runner]}
      note={t('{faction} mastery · New signature', { faction: t(name) })} />}
    {gained && wins < masteryGoal && <span>{runnerName(runner)} {t('beat')} {wins}/{masteryGoal} {t('Corp factions for')} {kitName(mastery[runner])}.</span>}
    {next && <span>{t('Recruit')} {runnerName(next)} · {recruitment(after, next, language).join(' · ')}</span>}
  </div>
}
