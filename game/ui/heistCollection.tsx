import { CardGallery, collectedArt, type ArtChoice } from './heistArt.tsx'
import { systemIds } from '../heist/systems.ts'
import { firstTrial } from '../heist/drafts.ts'
import { useState } from 'react'
import { contactIds } from '../heist/contacts.ts'
import { maxSecurity, signatures, type Collection, type Prep, type RunnerKey } from '../heist/model.ts'
import { defeated, factionOf, factions, kitCount, mastered, mastery, masteryGoal, runnerIds, teams } from '../heist/roster.ts'
import { factions as factionNames } from './deckPicker.tsx'
import { HeistCard } from './heistCards.tsx'
import { LootGallery } from './heistLoot.tsx'
import { runnerName } from './heistRunners.tsx'
import { Glyph } from './icons.tsx'
import { Modal } from './shared.tsx'

export function Guide({ learn }: { learn?: () => void }) {
  return <div className="heistGuide">
    <section>
      <h3><Glyph name="target" /> How to win</h3>
      <p>Three raids earn loot for your deck. Lost raids still advance the heist.</p>
      <p>In the finale, steal <b>7 agenda points</b> before the Corp scores 7.</p>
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
      <p>The Corp keeps that site’s system. Your earlier loot and intel carry over.</p>
      <p>A flatline (more damage than cards in hand) or concession ends the heist. Abandoning also skips the debrief and forfeits this heist’s progress.</p>
    </details>
    <details>
      <summary>What can I keep?</summary>
      <p>One new loot card becomes a starting kit, even after a loss. Crew, contacts and records stay. Hardware, intel and credits reset.</p>
      <p>From heist {firstTrial}, trial kits are an alternative to loot. They expire at debrief.</p>
    </details>
    {!learn && <details>
      <summary>How do I raise security?</summary>
      <p>A finale win at your highest level unlocks the next. Security IV wins earn Overdrive art for stolen hardware, or for the last skipped site if you have none.</p>
    </details>}
  </div>
}

export const totalKits = signatures.length + runnerIds.length
export { kitCount }

export function CollectionBook({ choice, collection, signature, choose, migrated, close, runner, track }: {
  choice: ArtChoice; collection: Collection; signature: string; runner?: RunnerKey
  track?: (job: Prep) => void
  choose?: (id: string, as?: RunnerKey) => void; migrated: boolean; close: () => void
}) {
  const { unlocked, clears } = collection
  const earned = mastered(collection)
  const [tab, show] = useState(signatures.includes(signature) ? 'loot' : 'mastery')
  return <Modal wide close={close} label={tab === 'guide' ? 'Heist guide' : 'Collection'}>
    {tab !== 'art' && tab !== 'loot' && <><small>{kitCount(collection)}/{totalKits} signatures · {Object.keys(collection.favors ?? {}).length}/{contactIds.length} loans
      {maxSecurity(collection) === 4 && <> · {Object.values(clears).filter(level => level === 4).length}/{totalKits} cleared IV</>}
    </small>
    <h2>{tab === 'guide' ? 'Heist guide' : 'Collection'}</h2></>}
    <div className="kitTabs collectionTabs" role="group" aria-label="Heist collection">
      <button aria-pressed={tab === 'loot'} onClick={() => show('loot')}>Loot<span> · {unlocked.length}/{signatures.length}</span></button>
      <button aria-pressed={tab === 'mastery'} onClick={() => show('mastery')}>Mastery<span> · {earned.length}/{runnerIds.length}</span></button>
      <button aria-pressed={tab === 'art'} onClick={() => show('art')}>Card art<span> · {collectedArt(choice.cardStyles).length}/{systemIds.length}</span></button>
      <button aria-pressed={tab === 'guide'} onClick={() => show('guide')}>Guide</button>
    </div>
    {tab === 'art' ? <CardGallery choice={choice} /> : tab === 'guide' ? <Guide /> : tab === 'mastery' ? <>
      <p>Beat two Corp factions with one Runner to unlock their signature for the whole faction. A trial lets you use the kit for one heist.</p>
      {factions.map(f => <section className="contactCards" key={f} data-team={f}>
        <h3>{factionNames[f]}</h3>
        {teams[f].map(r => {
          const id = mastery[r], owned = earned.includes(r)
          const as = runner && factionOf(runner) === f ? runner : r
          return <HeistCard key={id} id={id} unlock={id} selected={id === signature}
            note={!owned ? runnerName(r) + ' · ' + defeated(collection, r) + '/' + masteryGoal + ' factions' :
              choose ? 'Plan as ' + runnerName(as) : 'Unlocked by ' + runnerName(r)}
            select={choose && owned ? () => { choose(id, as); close() } : undefined} />
        })}
      </section>)}
    </> : <LootGallery c={collection} signature={signature} migrated={migrated} planning={!!runner} track={track}
      choose={choose && (id => { choose(id); close() })} />}
  </Modal>
}
