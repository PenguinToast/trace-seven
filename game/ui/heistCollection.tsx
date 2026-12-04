import { CardGallery, collectedArt, type ArtChoice } from './heistArt.tsx'
import { systemIds } from '../heist/systems.ts'
import { firstTrial } from '../heist/drafts.ts'
import { useState } from 'react'
import { signatures, type Collection, type Prep, type RunnerKey } from '../heist/model.ts'
import { defeated, factionOf, mastered, mastery, masteryGoal, runnerIds } from '../heist/roster.ts'
import { factions as factionNames } from './deckPicker.tsx'
import { HeistBook } from './heistBook.tsx'
import { KitGallery, KitTile, LootGallery } from './heistLoot.tsx'
import { masteryRequirement, runnerName } from './heistRunners.tsx'
import { title } from './heistCards.tsx'
import { Glyph } from './icons.tsx'
import './heistCollection.css'

export function Guide({ learn }: { learn?: () => void }) {
  return <div className="heistGuide">
    <section>
      <h3><Glyph name="target" /> How to win</h3>
      <p>Win raids to add loot to your deck. After three raids, you face the Corp in the finale.</p>
      <p>Steal <b>7 agenda points</b> before the Corp scores 7.</p>
    </section>
    <section>
      <h3><Glyph name="hq" /> How to breach</h3>
      <p>Run a server. Getting past its ice and reaching the cards inside is a breach.</p>
      <p><b>Archives</b> · Discard &nbsp; <b>HQ</b> · Hand &nbsp; <b>R&amp;D</b> · Deck</p>
    </section>
    {learn && <button className="bare heistLearn" onClick={learn}><Glyph name="guide" /> New to Netrunner? Learn to play <Glyph name="arrow" /></button>}
    <details>
      <summary>What’s in my starting hand?</summary>
      <p>One lead, one support card and three random cards. You can redraw the random cards once.</p>
      <p>Your lead is your signature or a loot card. Support comes from your six-card sideboard, editable from heist 2.</p>
    </details>
    <details>
      <summary>How do raids help in the finale?</summary>
      <p>HQ breaches reveal the Corp’s plan. R&amp;D breaches reveal its main ice type. The finale starts with two free installs.</p>
      <p>A raid win adds loot to your deck, plus either the site bonus or extra finale credits.</p>
    </details>
    <details>
      <summary>What happens if I lose?</summary>
      <p>Lose a raid and the route continues. The Corp keeps that site’s system. You keep your earlier loot and intel.</p>
      <p>A flatline (more damage than cards in hand) or concession ends the heist. Abandoning also skips the debrief and forfeits this heist’s progress.</p>
    </details>
    <details>
      <summary>What can I keep?</summary>
      <p>At debrief, keep one new loot card as a starting kit, even after a loss. Your crew, contacts and records stay. Hardware, intel and credits reset.</p>
      <p>From heist {firstTrial}, trial kits are an alternative to loot. They expire at debrief.</p>
    </details>
    {!learn && <details>
      <summary>How do I raise security?</summary>
      <p>A finale win at your highest level unlocks the next. Security IV wins earn Overdrive art for stolen hardware, or for the last skipped site if you have none.</p>
    </details>}
  </div>
}

type ChooseKit = (id: string, as?: RunnerKey) => void

function MasteryGallery({ c, runner, signature, choose }: {
  c: Collection; runner?: RunnerKey; signature: string; choose?: ChooseKit
}) {
  const [pick, select] = useState(() => runnerIds.find(r => mastery[r] === signature) ?? runner ?? 'criminal')
  const id = mastery[pick], faction = factionOf(pick)
  const as = runner && factionOf(runner) === faction ? runner : pick
  const earned = mastered(c)
  const unlocked = earned.includes(pick)
  return <KitGallery id={id} mastery
    header={<small>Runner signatures · {earned.length}/{runnerIds.length}</small>}
    status={runnerName(pick) + ' · ' + factionNames[faction]}
    footer={<>
      <span>{!unlocked ? masteryRequirement(c, pick) : !choose && signature === id ? 'Your current signature' :
        'Available to all ' + factionNames[faction] + ' Runners.'}</span>
      {unlocked && choose && <button className="primary" onClick={() => choose(id, as)}>
        {runner === as ? 'Use this kit' : 'Plan as ' + runnerName(as)} <Glyph name="arrow" />
      </button>}
    </>}>
    {runnerIds.map(r => {
      const owned = earned.includes(r)
      const count = defeated(c, r) + '/' + masteryGoal
      return <KitTile key={r} id={mastery[r]} selected={pick === r} locked={!owned} team={factionOf(r)}
        label={runnerName(r) + ' · ' + title(mastery[r]) + ' · ' + (owned ? 'Unlocked' : count + ' factions')}
        mark={owned ? <Glyph name="check" /> : count} caption={runnerName(r)} onClick={() => select(r)} />
    })}
  </KitGallery>
}

export function CollectionBook({ choice, collection, signature, choose, migrated, close, runner, track }: {
  choice: ArtChoice; collection: Collection; signature: string; runner?: RunnerKey
  track?: (job: Prep) => void
  choose?: ChooseKit; migrated: boolean; close: () => void
}) {
  const chooseKit = choose && ((id: string, as?: RunnerKey) => { choose(id, as); close() })
  return <HeistBook title="Collection" close={close} initial={signatures.includes(signature) ? 'Loot' : 'Mastery'}
    pages={[
      { name: 'Loot', count: collection.unlocked.length + '/' + signatures.length,
        content: <LootGallery c={collection} signature={signature} migrated={migrated} planning={!!runner} track={track} choose={chooseKit} /> },
      { name: 'Mastery', count: mastered(collection).length + '/' + runnerIds.length,
        content: <MasteryGallery c={collection} runner={runner} signature={signature} choose={chooseKit} /> },
      { name: 'Card art', count: collectedArt(choice.cardStyles).length + '/' + systemIds.length,
        content: <CardGallery choice={choice} /> },
      { name: 'Guide', content: <Guide /> },
    ]} />
}
