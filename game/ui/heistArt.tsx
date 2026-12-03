import { useMotionPreferences } from './motionPreferences.tsx'
import { useState } from 'react'
import { equipStyles, type CardStyles } from '../cardStyles.ts'
import { overdriveArt, overdriveId } from '../heist/overdrive.ts'
import { systemId, type Form } from '../heist/physical.ts'
import { systemIds, systems, type System } from '../heist/systems.ts'
import { mediaUrl } from '../mediaUrl.ts'
import { cards } from '../catalog.ts'
import { Glyph } from './icons.tsx'
import { Details, Modal } from './shared.tsx'
import { ArtworkContext, originalArt } from './cards/artwork.ts'
import './heistArt.css'

export type ArtChoice = { cardStyles: CardStyles; setCardStyles: (styles: CardStyles) => void }
export const collectedArt = (styles: CardStyles) => systemIds.filter(s => styles.unlocked.includes(overdriveId(s)))
const forms = { agenda: 'Agenda', contract: 'Contract', hardware: 'Hardware', upgrade: 'Upgrade' }
const variant = (system: System, form: Form, motion = false) => mediaUrl(overdriveArt(systemId(system, form), motion))

function Print({ system, form, alternate }: { system: System; form: Form; alternate: boolean }) {
  const [reading, inspect] = useState(false)
  const card = cards[systemId(system, form)]
  const { animateArt } = useMotionPreferences()
  const art = alternate ? variant(system, form, animateArt) : card.art
  const name = (alternate ? 'Overdrive' : 'Classic') + ' · ' + card.title + ' · ' + forms[form]
  return <>
    <button className="bare printCard" data-printing="" data-preview={art} aria-label={'Inspect ' + name}
      aria-haspopup="dialog" onClick={() => inspect(true)}>
      <img key={art} alt={name} src={art} draggable="false" />
    </button>
    {reading && <Modal wide close={() => inspect(false)} label={name}>
      <ArtworkContext.Provider value={originalArt}>
        <Details card={{ ...card, art }} />
      </ArtworkContext.Provider>
    </Modal>}
  </>
}

export function CardGallery({ choice }: { choice: ArtChoice }) {
  const { cardStyles, setCardStyles } = choice
  const owned = collectedArt(cardStyles)
  const [system, select] = useState(owned[0] ?? 'switchboard')
  const [form, change] = useState<Form>('agenda')
  const [alternate, preview] = useState(true)
  const { name } = systems[system]
  const id = overdriveId(system)
  const unlocked = owned.includes(system)
  const equipped = cardStyles.equipped.includes(id)
  const all = owned.every(s => cardStyles.equipped.includes(overdriveId(s)))
  const active = alternate === equipped
  return <div className="cardGallery">
    <section className="printStage">
      <Print system={system} form={form} alternate={alternate} />
      <div className="printSwitch" role="group" aria-label="Preview card style">
        <button aria-pressed={!alternate} onClick={() => preview(false)}>Classic</button>
        <button aria-pressed={alternate} onClick={() => preview(true)}>Overdrive</button>
      </div>
    </section>
    <section className="printSelector">
      <header><small>Overdrive · {owned.length}/{systemIds.length}<span> unlocked</span></small>
        {!!owned.length && <button className="bare" onClick={() => setCardStyles(equipStyles(cardStyles, owned.map(overdriveId), !all))}>
          {all ? 'Restore all Classics' : 'Equip all unlocked'}
        </button>}
      </header>
      <div className="systemSwatches" role="group" aria-label="Choose a system">
        {systemIds.map(s => {
          const locked = !owned.includes(s), inUse = cardStyles.equipped.includes(overdriveId(s))
          const title = systems[s].name
          return <button key={s} aria-pressed={s === system} data-locked={locked || undefined}
            aria-label={title + (locked ? ' · Locked' : inUse ? ' · Overdrive equipped' : ' · Classic equipped')}
            onClick={() => { select(s); preview(true) }}>
            <img alt="" src={variant(s, 'agenda')} />
            {(locked || inUse) && <Glyph name={locked ? 'lock' : 'check'} />}
            <span>{title}</span>
          </button>
        })}
      </div>
      <div className="printInfo">
        <h3>{name}</h3>
        <div className="printForms" role="group" aria-label="Preview card form">
          {(Object.keys(forms) as Form[]).map(f =>
            <button key={f} onClick={() => change(f)} aria-pressed={form === f}>{forms[f]}</button>)}
        </div>
        <div className="printStatus" aria-live="polite">
          {!unlocked ? <><Glyph name="lock" /><span>Win Security IV with <b>{name}</b> hardware. No hardware? Earn art for the final site you skipped.</span></>
            : <><span>All four forms.<br />Same card effects.</span>
              <button className={active ? 'bare' : 'primary'} disabled={active}
                onClick={() => setCardStyles(equipStyles(cardStyles, [id], alternate))}>
                {active && <Glyph name="check" />}{active ? (equipped ? 'Overdrive equipped' : 'Classic equipped') : alternate ? 'Equip Overdrive' : 'Equip Classic'}
              </button></>}
        </div>
      </div>
    </section>
  </div>
}

export function ArtReward({ ids, choice, close }: { ids: string[]; choice: ArtChoice; close: () => void }) {
  const systemsWon = collectedArt(choice.cardStyles).filter(s => ids.includes(overdriveId(s)))
  if (!systemsWon.length) return null
  return <Modal wide label="Overdrive unlocked" close={close}>
    <div className="artReward">
      <small>New card art · Security IV cleared</small>
      <h2>Overdrive unlocked</h2>
      <div className="rewardPrints">
        {systemsWon.map(s => <Print key={s} system={s} form="hardware" alternate />)}
      </div>
      <p>All four forms unlocked. Change styles in Collection → Card art.</p>
      <footer>
        <button onClick={close}>Keep Classic</button>
        <button className="primary" onClick={() => {
          choice.setCardStyles(equipStyles(choice.cardStyles, systemsWon.map(overdriveId), true))
          close()
        }}>Equip Overdrive</button>
      </footer>
    </div>
  </Modal>
}
