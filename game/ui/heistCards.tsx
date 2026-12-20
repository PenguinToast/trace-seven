import type { Language } from './i18n/translator.ts'
import { catalogKey } from './i18n/messages.ts'
import { display, type LocalizedTitle } from './i18n/slots.ts'
import { useLanguage } from './i18n/language.tsx'
import { useCardArt } from './cards/artwork.ts'
import { cardLabel } from './cards/names.ts'
import { useState } from 'react'
import { cards, type Card } from '../catalog.ts'
import { factions, factionOf } from '../heist/roster.ts'
import { factions as factionNames } from './deckPicker.tsx'
import { factionSupport, kitFor, kits, runnerKitFor, type ChoiceGain } from '../heist/kits.ts'
import { heistEdition, type Heist, type Job, type RunnerKey } from '../heist/model.ts'
import { raidGoal } from '../heist/timing.ts'
import { Glyph } from './icons.tsx'
import { handoff, type HeistSlot } from './heistMotion.ts'
import { Details, Modal, identityName } from './shared.tsx'

export const goals: Record<Job, string> = {
  warehouse: 'Breach Archives, then HQ.',
  relay: 'Breach HQ and R&D in the same turn.',
  evidence: 'Steal or trash 2 Corp cards.',
  exchange: `Access ${raidGoal('exchange')} cards total from HQ or R&D.`,
  vault: 'Breach 2 different remote servers.',
  lab: 'Breach R&D on two different turns.',
  switchyard: 'Breach all 3 central servers.',
  skyhook: 'Breach R&D, then HQ, then R&D.',
  sluice: 'Breach a remote, then Archives.',
  hq: 'Steal 7 agenda points. Any server counts.',
}
export const breakerTips: Record<string, string> = {
  makler: 'First full break each turn pays 1₡',
  curupira: '3 full breaks bank a barrier bypass',
  sang_kancil: '+2 strength for 1₡ during run events',
  cats_cradle: 'Corp pays +1₡ to rez each code gate',
  boi_tata: '−1₡ per ability after trashing your own install',
  num: 'Strength 8 · 2₡ per subroutine',
  orca: '2₡ breaks all · recharge a card',
  echelon: '+1 strength per installed breaker',
}
const tips: Record<string, string> = {
  ...breakerTips,
  docklands_pass: 'See an extra card on your first HQ breach each turn.',
  swift: 'Recover a click on your first run event each turn.',
  conduit: 'R&D runs build counters. Each adds an access on Conduit runs.',
  wake_implant_v2a_jrj: 'Charge up on HQ. Spend counters for extra R&D accesses.',
  pichacao: 'Gain a click when you pass the chosen ice.',
  chisel: 'Wear down a piece of ice until you trash it.',
  tsakhia_bankhar_gantulga: 'Take net damage in place of subroutines.',
  jeitinho: 'Can score at turn end after successful runs on all 3 centrals. 3 copies win.',
  cleaver: '1₡ breaks up to 2 barrier subroutines',
  pressure_spike: '2₡ for +3 strength, or +9 once per run at Threat 4',
  unity: '1₡ adds 1 strength per installed breaker',
  buzzsaw: '1₡ breaks up to 2 code gate subroutines',
  carmen: '1₡ per sentry subroutine',
  bukhgalter: 'First full break each turn pays 2₡',
  marjanah: '1₡ breaks after a successful run',
  shibboleth: '1₡ per code gate subroutine',
  euler: '2₡ breaks up to 2 · Free on install turn',
  gauss: '1₡ per barrier subroutine',
  odore: '2₡ breaks all sentry subroutines',
  dreamnet: 'Draw on the first successful run each turn',
  cacophony: 'Steals and trashes charge Sabotage 3',
  azimat: '2 recurring credits to trash cards',
  k2cp_turbine: '+2 strength to non-AI breakers',
  // Jobs from earlier editions retain their original stock.
  jailbreak: 'Draw and access an extra card on HQ or R&D.',
  bravado: 'Get paid to run a protected server.',
  boomerang: 'Break two subroutines on the chosen ice.',
  tread_lightly: 'Make ice cost 3 more to rez during a run.',
  overclock: 'Get 5 credits to spend on a run.',
}
// English abbreviations keep narrow kit captions readable. A translated
// title always takes precedence, and inspection uses the full card name.
function kitTitle({ id, title }: Card & { title: LocalizedTitle }, name: Language['name']): LocalizedTitle {
  if (title !== cards[id].title) return title
  if (id === 'tsakhia_bankhar_gantulga') return name('Bankhar') ?? title
  if (id === 'wake_implant_v2a_jrj') return name('WAKE Implant') ?? title
  return title
}

export type HeistText = ReturnType<typeof useHeistText>

export function useHeistText() {
  const { t, title, phrase, list, card, name, names } = useLanguage()
  const cardName = (id: string): LocalizedTitle => card(cards[id]).title
  const kitName = (id: string): LocalizedTitle => kitTitle(card(cards[id]), name)
  const runnerName = (runner: RunnerKey | Pick<ReturnType<typeof runnerKitFor>, 'title' | 'identity'>): LocalizedTitle => {
    const kit = typeof runner === 'string' ? runnerKitFor(runner) : runner
    return name(kit.title) ?? identityName(cardName(kit.identity))
  }
  return { t, title, phrase, list, card, cardName, kitName, runnerName, names }
}

// Each successful pickup replaces the next slot in the fixed-size deck.
// Jeitinho also needs its third copy for the alternate victory condition.
export function lootSwap(h: Heist, loot: string, { t, kitName, list }: HeistText) {
  const extra = loot === 'jeitinho'
  const outgoing = h.loot.length === 0 ? ['2 ' + kitName('side_hustle')] : h.loot.length === 1
    ? ['2 ' + kitName('verbal_plasticity')] : ['1 ' + kitName('sure_gamble'), '1 ' + kitName('clean_getaway')]
  if (extra) outgoing.push('1 ' + kitName('daily_casts'))
  return t('{incoming} replace {outgoing}.', {
    incoming: display((extra ? '3 ' : '2 ') + kitName(loot)),
    outgoing: display(list(outgoing)),
  })
}

export function gainHelp(g: ChoiceGain, { t, kitName, list }: HeistText) {
  const names = list(g.cards.map(kitName), 'disjunction')
  if (g.from === 'loot') return t('{card} joined your deck. For the rest of this heist, you can choose {names} as your support card.', {
    card: kitName(g.kit),
    names: display(names),
  })
  const source = g.from === 'alternates'
    ? t('Your collection unlocked alternate breakers. They become available after raid 1 of each heist.')
    : t('Finishing your first raid unlocks spare breakers, even on a loss.')
  return source + ' ' + t('Choose {names} as your support card to start with it in hand. Pay to install it.', { names: display(names) })
}

function SabotageTip() {
  const { t } = useLanguage()
  return <section className="futureKit">
    <small>{t('Sabotage 3')}</small>
    <p>{t('The Corp sends three cards to Archives. It picks from HQ and takes the rest unseen from the top of R&D.')}</p>
  </section>
}

const gearStates = {
  installed: { label: 'Installed', icon: 'check' },
  support: { label: 'Support', icon: 'hand' },
  deck: { label: 'In deck', icon: 'deck' },
  out: { label: 'Left out', icon: 'removed' },
} as const
export type GearState = keyof typeof gearStates

function GearBadge({ state }: { state: GearState }) {
  const { t } = useLanguage()
  const { icon, label } = gearStates[state]
  return <span className="gearState" data-state={state}><Glyph name={icon} />{t(label)}</span>
}

export function CardLink({ id, note, state, thumbnail }: { id: string; note?: string; state?: GearState; thumbnail?: boolean }) {
  const { card: localize, t, name } = useLanguage()
  const [detail, show] = useState(false)
  const card = localize(cards[id])
  const art = useCardArt()(card.art)
  return <>
    <button className={thumbnail ? 'heistLink cityReward' : 'heistLink'} data-preview={art} aria-label={t('Inspect') + ' ' + cardLabel(card.title)}
      aria-description={state ? t(gearStates[state].label) : note} aria-haspopup="dialog" onClick={() => show(true)}>
      {thumbnail && <i aria-hidden="true" style={{ backgroundImage: 'url(' + art + ')' }} />}
      {note && <span>{note}</span>}{card.type === 'identity' ? identityName(card.title) : kitTitle(card, name)}
      {state && <GearBadge state={state} />}
    </button>
    {detail && <HeistDetails id={id} close={() => show(false)} />}
  </>
}

export function Kit({ id, h }: { id: string; h?: Heist }) {
  const { t, names } = useLanguage()
  const kit = kitFor(h ?? { edition: heistEdition }, id)
  const local = factionSupport(id, factionOf(h?.runner ?? 'criminal'))
  return <>
    <p>{names(t(catalogKey(kit.plan)))}</p>
    {!h && local ? <>
      <p>{t('One shared support card and one from your faction.')}</p>
      <div className="heistLinks">
        <CardLink id={kit.support[0]} note={t('All Runners')} />
        {factions.map(f => <CardLink key={f} id={factionSupport(id, f)} note={t(factionNames[f])} />)}
      </div>
    </> : <div className="heistLinks">{kit.support.map(s => <CardLink key={s} id={s}
      note={t(s === local ? factionNames[factionOf(h?.runner ?? 'criminal')] : 'Support')} />)}</div>}
  </>
}

export function HeistCard({ id, note, tipKey = tips[id] ?? kits[id]?.plan, select, selected, unlock, preview, pending, h, slot, states }: {
  id: string; note?: string; tipKey?: string; select?: () => void; selected?: boolean
  unlock?: string; preview?: boolean; pending?: boolean; h?: Heist
  slot?: HeistSlot; states?: GearState[]
}) {
  const { card, t, name, names } = useLanguage()
  const [inspect, show] = useState(false)
  const c = card(cards[id])
  const art = useCardArt()(c.art)
  const tip = tipKey && names(t(catalogKey(tipKey)))
  const title = cardLabel(c.title)
  const inspectLabel = t('Inspect') + ' ' + title
  const read = () => show(true)
  return <div className="heistCard" data-selected={selected || undefined} data-pending={pending || undefined}>
    <button className="heistPick" data-preview={select ? undefined : art} onClick={e => {
      if (slot && select) handoff(e.currentTarget.querySelector('.heistArt'), art, slot)
      if (select) select()
      else read()
    }}
      aria-label={select ? title : inspectLabel}
      aria-description={[...(states ?? []).map(state => t(gearStates[state].label)), note, tip].filter(Boolean).join('. ')}
      aria-pressed={select && selected} aria-haspopup={select ? undefined : 'dialog'}>
      <span className="heistArt" style={{ backgroundImage: 'url(' + art + ')' }} />
      <span className="heistCaption">
        {note && <small>{note}</small>}
        <strong>{kitTitle(c, name)}{states?.map(state => <GearBadge key={state} state={state} />)}</strong>
        {!preview && tip && <span>{tip}</span>}
      </span>
      {selected && !states && <span className="heistChosen"><Glyph name="check" /></span>}
    </button>
    {select && <button className="heistRead" data-preview={art} aria-label={inspectLabel} aria-haspopup="dialog" onClick={read}>
      <Glyph name="info" />
    </button>}
    {inspect && <HeistDetails id={id} unlock={unlock} h={h} close={() => show(false)} />}
  </div>
}

export function HeistDetails({ id, unlock, h, close }: {
  id: string; unlock?: string; h?: Heist; close: () => void
}) {
  const { cardName, kitName, t } = useHeistText()
  return <Modal wide label={cardName(id)} close={close}>
    <Details card={cards[id]}>
      {id === 'cacophony' && <SabotageTip />}
      {unlock && <section className="futureKit">
        <small>{unlock === id ? t('As your signature') : t('Future signature') + ' · ' + kitName(unlock)}</small>
        <Kit id={unlock} h={h} />
      </section>}
    </Details>
  </Modal>
}
