import { cardLabel } from './cards/names.ts'
import { visibleLimit } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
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

export type ArtChoice = { canPersonalize: boolean; cardStyles: CardStyles; setCardStyles: (styles: CardStyles) => void }
export const collectedArt = (styles: CardStyles) => systemIds.filter(s => styles.unlocked.includes(overdriveId(s)))
export const printChallenge = 'Win the Security IV finale with {system} hardware. If you have no hardware, you earn art for the site you skipped.'
const forms = { agenda: 'Agenda', contract: 'Contract', hardware: 'Hardware', upgrade: 'Upgrade' } as const
export const variant = (system: System, form: Form, motion = false) => mediaUrl(overdriveArt(systemId(system, form), motion))

function Print({ system, form, alternate }: { system: System; form: Form; alternate: boolean }) {
  const { t, card: localize } = useLanguage()
  const [reading, inspect] = useState(false)
  const card = cards[systemId(system, form)]
  const { animateArt } = useMotionPreferences()
  const art = alternate ? variant(system, form, animateArt) : card.art
  const name = t(alternate ? 'Overdrive' : 'Classic') + ' · ' + cardLabel(localize(card).title) + ' · ' + t(forms[form])
  return <>
    <button className="bare printCard" data-printing="" data-preview={art} aria-label={t('Inspect') + ' ' + name}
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

export function EquipPrints({ choice }: { choice: ArtChoice }) {
  const { t } = useLanguage()
  const { cardStyles, setCardStyles } = choice
  const owned = collectedArt(cardStyles).map(overdriveId)
  if (!choice.canPersonalize || !owned.length) return null
  const all = owned.every(id => cardStyles.equipped.includes(id))
  return <button className="bare" onClick={() => setCardStyles(equipStyles(cardStyles, owned, !all))}>
    {t(all ? 'Restore all Classics' : 'Equip all unlocked')}
  </button>
}

export function CardGallery({ choice, fixed }: { choice: ArtChoice; fixed?: System }) {
  const { t } = useLanguage()
  const { cardStyles, setCardStyles } = choice
  const owned = collectedArt(cardStyles)
  const [system, select] = useState(fixed ?? owned[0] ?? 'switchboard')
  const [form, change] = useState<Form>('agenda')
  const [alternate, preview] = useState(true)
  const { name } = systems[system]
  const id = overdriveId(system)
  const unlocked = owned.includes(system)
  const equipped = cardStyles.equipped.includes(id)
  const active = alternate === equipped
  return <div className="cardGallery">
    <section className="printStage">
      <Print system={system} form={form} alternate={alternate} />
      <div className="printSwitch" role="group" aria-label={t('Preview card style')}>
        <button aria-pressed={!alternate} onClick={() => preview(false)}>{t('Classic')}</button>
        <button aria-pressed={alternate} onClick={() => preview(true)}>{t('Overdrive')}</button>
      </div>
    </section>
    <section className="printSelector">
      {!fixed && <>
        <header><small>{t('Overdrive ·')} {owned.length}/{systemIds.length}<span> {t('unlocked')}</span></small>
          <EquipPrints choice={choice} />
        </header>
        <div className="systemSwatches" role="group" aria-label={t('Choose a system')}>
          {systemIds.map(s => {
            const locked = !owned.includes(s), inUse = cardStyles.equipped.includes(overdriveId(s))
            const title = systems[s].name
            return <button key={s} aria-pressed={s === system} data-locked={locked || undefined}
              aria-label={t(title) + ' · ' + t(locked ? 'Locked' : inUse ? 'Overdrive equipped' : 'Classic equipped')}
              onClick={() => select(s)}>
              <img alt="" src={variant(s, 'agenda')} />
              {(locked || inUse) && <Glyph name={locked ? 'lock' : 'check'} />}
              <span>{t(title)}</span>
            </button>
          })}
        </div>
      </>}
      <div className="printInfo">
        {!fixed && <h3>{t(name)}</h3>}
        <div className="printForms" role="group" aria-label={t('Preview card form')}>
          {(Object.keys(forms) as Form[]).map(f =>
            <button key={f} onClick={() => change(f)} aria-pressed={form === f}>{t(forms[f])}</button>)}
        </div>
        <div className="printStatus" aria-live="polite">
          {!unlocked ? <><Glyph name="lock" /><span>{t(printChallenge, { system: t(name) })}</span></>
            : !choice.canPersonalize ? <span>{t('Create an account to equip your rewards.')}</span>
            : <><span>{t('All four forms.')}<br />{t('Same card effects.')}</span>
              <button className={active ? 'bare' : 'primary'} disabled={visibleLimit(active, 'selection')}
                onClick={() => setCardStyles(equipStyles(cardStyles, [id], alternate))}>
                {active && <Glyph name="check" />}{t(active ? (equipped ? 'Overdrive equipped' : 'Classic equipped') : alternate ? 'Equip Overdrive' : 'Equip Classic')}
              </button></>}
        </div>
      </div>
    </section>
  </div>
}

export function ArtReward({ ids, choice, close }: { ids: string[]; choice: ArtChoice; close: () => void }) {
  const { t } = useLanguage()
  const systemsWon = collectedArt(choice.cardStyles).filter(s => ids.includes(overdriveId(s)))
  if (!systemsWon.length) return null
  return <Modal wide label={t('Overdrive unlocked')} close={close}>
    <div className="artReward">
      <small>{t('New card art · Security IV cleared')}</small>
      <h2>{t('Overdrive unlocked')}</h2>
      <div className="rewardPrints">
        {systemsWon.map(s => <Print key={s} system={s} form="hardware" alternate />)}
      </div>
      <p>{t(choice.canPersonalize ? 'All four forms unlocked. Change styles in Collection → Card art.' : 'Create an account to equip your rewards.')}</p>
      <footer>
        <button onClick={close}>{t(choice.canPersonalize ? 'Keep Classic' : 'Close')}</button>
        {choice.canPersonalize && <button className="primary" onClick={() => {
          choice.setCardStyles(equipStyles(choice.cardStyles, systemsWon.map(overdriveId), true))
          close()
        }}>{t('Equip Overdrive')}</button>}
      </footer>
    </div>
  </Modal>
}
