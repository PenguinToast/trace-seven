import { useState } from 'react'
import { cards } from '../catalog.ts'
import { kitFor, trialKeeps } from '../heist/kits.ts'
import { raid, type Heist } from '../heist/model.ts'
import { CardLink, HeistCard, useHeistText } from './heistCards.tsx'
import { missionName } from './heistContracts.tsx'
import { Glyph } from './icons.tsx'
import { Modal } from './shared.tsx'
import './heistDraft.css'

export function LootDraft({ before, options, picked, choose, owned, chosen }: {
  before: Heist; options: string[]; picked: string; choose: (id: string) => void; owned: boolean; chosen: boolean
}) {
  const { t, kitName, list } = useHeistText()
  const [open, show] = useState(!chosen)
  const kept = kitName(trialKeeps[before.loot.length])
  const outgoing = before.loot.length === 2 ? kitName('clean_getaway') : kept
  return <>
    <button className="bare changeLoot" data-heist-slot="loot" aria-haspopup="dialog"
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}
      aria-label={t('Change loot') + ' · ' + kitName(picked)}>
      <Glyph name="swap" />
      <span className="lootNames">{options.map(id =>
        <span key={id} aria-hidden={id !== picked}>{t('Change loot ·')} {kitName(id)}</span>)}</span>
    </button>
    {open && <Modal wide label={t("Choose loot")} close={() => show(false)}>
      <section className="lootDraft">
        <header>
          <small>{t('Raid')} {before.stage} · {t(missionName(raid(before)!))}</small>
          <h2>{t('Choose loot')}</h2>
        </header>
        <div className="draftPair">
          {options.map((id, index) => {
            const trial = index === 1
            const { support } = kitFor(before, id)
            return <section key={id} data-trial={trial || undefined}>
              <HeistCard id={id} h={before} selected={picked === id} slot="loot"
                select={() => { choose(id); show(false) }}
                note={t(trial ? 'Trial · This heist only' : owned ? 'Loot · Already unlocked' : 'Loot · Can keep at debrief')} />
              <div className="draftSupport">
                <small>{trial ? '1×' : id === 'jeitinho' ? '3×' : '2×'} {t('in deck ·')} {cards[id].cost}{t('₡ to install')}</small>
                <span>{t('Replaces')} {trial ? '1 ' + outgoing : kept === outgoing ? '2 ' + kept : list([kept, outgoing])}
                  {id === 'jeitinho' && ' + 1 ' + kitName('daily_casts')}</span>
                <div className="heistLinks gainNames">
                  <span>{t('Adds deck options')}</span>
                  {support.map(card => <CardLink key={card} id={card} />)}
                </div>
              </div>
            </section>
          })}
        </div>
        <p>{t('You can change your pick until the next job starts.')}</p>
      </section>
    </Modal>}
  </>
}
