import { useState } from 'react'
import { cards } from '../catalog.ts'
import { kitFor, trialKeeps } from '../heist/kits.ts'
import { raid, type Heist } from '../heist/model.ts'
import { CardLink, HeistCard, title } from './heistCards.tsx'
import { missionName } from './heistContracts.tsx'
import { Glyph } from './icons.tsx'
import { Modal } from './shared.tsx'
import './heistDraft.css'

export function LootDraft({ before, options, picked, choose, owned }: {
  before: Heist; options: string[]; picked: string; choose: (id: string) => void; owned: boolean
}) {
  const [open, show] = useState(true)
  const kept = title(trialKeeps[before.loot.length])
  const outgoing = before.loot.length === 2 ? 'Clean Getaway' : kept
  return <>
    <button className="bare changeLoot" data-heist-slot="loot" aria-haspopup="dialog"
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}
      aria-label={'Change loot · ' + title(picked)}>
      <Glyph name="swap" />
      <span className="lootNames">{options.map(id =>
        <span key={id} aria-hidden={id !== picked}>Change loot · {title(id)}</span>)}</span>
    </button>
    {open && <Modal wide label="Choose loot" close={() => show(false)}>
      <section className="lootDraft">
        <header>
          <small>Raid {before.stage} · {missionName(raid(before)!)}</small>
          <h2>Choose one kit</h2>
        </header>
        <div className="draftPair">
          {options.map((id, index) => {
            const trial = index === 1
            const { support } = kitFor(before, id)
            return <section key={id} data-trial={trial || undefined}>
              <HeistCard id={id} h={before} selected={picked === id} slot="loot"
                select={() => { choose(id); show(false) }}
                note={trial ? 'Trial · This heist only' : owned ? 'Loot · Already unlocked' : 'Loot · Can keep at debrief'} />
              <div className="draftSupport">
                <small>{trial ? '1×' : id === 'jeitinho' ? '3×' : '2×'} in deck · {cards[id].cost}₡ to install</small>
                <span>Replaces {trial ? '1 ' + outgoing : kept === outgoing ? '2 ' + kept : kept + ' and ' + outgoing}
                  {id === 'jeitinho' && ' + 1 Daily Casts'}</span>
                <div className="heistLinks">{support.map(card => <CardLink key={card} id={card} />)}</div>
              </div>
            </section>
          })}
        </div>
        <p>Both support cards become sideboard options. You can switch kits until the next job starts.</p>
      </section>
    </Modal>}
  </>
}
