import { CardGallery, collectedArt, type ArtChoice } from './heistArt.tsx'
import { systemIds } from '../heist/systems.ts'
import { useState } from 'react'
import { contactIds, network } from '../heist/contacts.ts'
import { contacts, maxSecurity, recruited, signatures, type Collection, type RunnerKey } from '../heist/model.ts'
import { defeated, factionOf, factions, mastery, masteryGoal, runnerIds, teams } from '../heist/roster.ts'
import { factions as factionNames } from './deckPicker.tsx'
import { HeistCard } from './heistCards.tsx'
import { ContactStatus } from './heistContracts.tsx'
import { runnerName } from './heistRunners.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'
import { Modal } from './shared.tsx'

function Guide() {
  return <div className="heistGuide">
    <section>
      <h3><Glyph name="target" /> Three raids, one finale</h3>
      <p>You meet your opponent when you enter the first raid. Each Corp faction has three identities.</p>
      <p>Pick one job per row. Finish the objective to win its loot. If the Corp wins the raid, move on without it.</p>
      <p>In the finale, steal 7 agenda points before the Corp scores 7. Taking more damage than cards in hand ends the whole heist.</p>
    </section>
    <section>
      <h3><Glyph name="hq" /> Breach a server</h3>
      <p>Run a server and get past its defenses (ice) to access cards. Icebreakers are programs that let you stop the effects printed on ice.</p>
      <p><b>Archives</b> is the Corp’s discard pile. Breach <b>HQ</b> (hand) to learn its finale plan or <b>R&amp;D</b> (deck) to reveal the most common ice type.</p>
    </section>
    <section>
      <h3><Glyph name="hand" /> Your opening hand</h3>
      <p>Your <b>lead</b> is your starting signature or a loot card. Your <b>pin</b> is a card from six editable deck slots called the sideboard.</p>
      <p>Redraw the other three cards once per job. Your lead and pin stay in hand. After heist one, you can edit all six slots.</p>
    </section>
    <section>
      <h3><Glyph name="heist" /> What you keep</h3>
      <p>Raid loot replaces cards in your deck. Steal the optional system before finishing the job for its hardware, or leave it for finale credits.</p>
      <p>At debrief, keep one new loot kit for future heists. Recruits and contact progress stay. Hardware, credits and intel reset. Win Security IV to earn Overdrive art for stolen hardware. Bring none and you earn art for the final site you skipped.</p>
    </section>
  </div>
}

export const totalKits = signatures.length + runnerIds.length
const mastered = (c: Collection) => runnerIds.filter(r => defeated(c, r) >= masteryGoal)
export const kitCount = (c: Collection) => c.unlocked.length + mastered(c).length

export function CollectionBook({ choice, collection, signature, choose, migrated, close, runner, guide }: {
  choice: ArtChoice; collection: Collection; signature: string; runner?: RunnerKey; guide?: boolean
  choose?: (id: string, as?: RunnerKey) => void; migrated: boolean; close: () => void
}) {
  const { unlocked, clears } = collection
  const earned = mastered(collection)
  const [tab, show] = useState(guide ? 'guide' : signatures.includes(signature) ? 'loot' : 'mastery')
  return <Modal wide close={close} label={tab === 'guide' ? 'Heist guide' : 'Collection'}>
    {tab !== 'art' && <><small>{kitCount(collection)}/{totalKits} signatures · {Object.keys(collection.favors ?? {}).length}/{contactIds.length} loans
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
      <p>Win finales against two different Corp factions with the same Runner. Their signature becomes a starting option for the whole faction.</p>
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
    </> : <>
      <p>Keep one new loot card at debrief, even after a loss. Its kit becomes a starting option for every Runner. One support card changes with your faction.</p>
      {migrated && <p>Your unlocks and records carry over to these kits.</p>}
      <p>Invite one contact before your first raid. Earn the bonus to borrow their card. Do it with a second Runner to open an outpost and borrow on any route.</p>
      {contactIds.map(contact => {
        const name = network[contact].name
        const ids = signatures.filter(id => contacts[id] === name)
        return <section className="contactCards" key={name}>
          <h3><Glyph name={recruited(collection, contact) ? 'account' : 'lock'} /> {name}</h3>
          <ContactStatus id={contact} c={collection} />
          {ids.map(id => {
            const owned = unlocked.includes(id), clear = clears[id]
            return <HeistCard key={id} id={id} unlock={id} selected={id === signature}
              note={clear ? 'Cleared ' + levels[clear - 1] + (collection.perfect.includes(id) ? ' · Perfect heist' : '') :
                owned ? 'Available' : 'Locked'}
              select={choose && owned ? () => { choose(id); close() } : undefined} />
          })}
        </section>
      })}
    </>}
  </Modal>
}
