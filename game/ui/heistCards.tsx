import { useLanguage } from './i18n/language.tsx'
import { useCardArt } from './cards/artwork.ts'
import { useState } from 'react'
import { cards, type Card } from '../catalog.ts'
import { factions, factionOf } from '../heist/roster.ts'
import { factions as names } from './deckPicker.tsx'
import { factionSupport, kitFor, kits, type ChoiceGain } from '../heist/kits.ts'
import { heistEdition, type Heist, type Job } from '../heist/model.ts'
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
export function title(id: string, localize?: (card: Card) => Card) {
  const card = cards[id]
  const name = localize?.(card).title
  if (name && name !== card.title) return name
  return id === 'tsakhia_bankhar_gantulga' ? 'Bankhar' : id === 'wake_implant_v2a_jrj' ? 'WAKE Implant' : card.title
}

export function useHeistText() {
  const { t, locale, card } = useLanguage()
  const kitName = (id: string) => title(id, card)
  return { t, locale, card, kitName }
}

// Each successful pickup replaces the next slot in the fixed-size deck.
// Jeitinho also needs its third copy for the alternate victory condition.
export function lootSwap(h: Heist, loot: string, { t, kitName, locale }: ReturnType<typeof useHeistText>) {
  const extra = loot === 'jeitinho'
  const outgoing = h.loot.length === 0 ? ['2 ' + kitName('side_hustle')] : h.loot.length === 1
    ? ['2 ' + kitName('verbal_plasticity')] : ['1 ' + kitName('sure_gamble'), '1 ' + kitName('clean_getaway')]
  if (extra) outgoing.push('1 ' + kitName('daily_casts'))
  return t('{incoming} replace {outgoing}.')
    .replace('{incoming}', (extra ? '3 ' : '2 ') + kitName(loot))
    .replace('{outgoing}', new Intl.ListFormat(locale).format(outgoing))
}

export function gainHelp(g: ChoiceGain, { t, kitName, locale }: ReturnType<typeof useHeistText>) {
  const names = new Intl.ListFormat(locale, { type: 'disjunction' }).format(g.cards.map(kitName))
  if (g.from === 'loot') return t('{card} joined your deck. For the rest of this heist, you can choose {names} as your support card.')
    .replace('{card}', kitName(g.kit)).replace('{names}', names)
  const source = g.from === 'alternates'
    ? t('Your collection unlocked alternate breakers. They become available after raid 1 of each heist.')
    : t('Finishing your first raid unlocks spare breakers, even on a loss.')
  return source + ' ' + t('Choose {names} as your support card to start with it in hand. Pay to install it.').replace('{names}', names)
}

function SabotageTip() {
  const { t } = useLanguage()
  return <section className="futureKit">
    <small>{t('Sabotage 3')}</small>
    <p>{t('The Corp sends three cards to Archives. It picks from HQ and takes the rest unseen from the top of R&D.')}</p>
  </section>
}

export function CardLink({ id, note }: { id: string; note?: string }) {
  const { card: localize, t } = useLanguage()
  const [detail, show] = useState(false)
  const card = localize(cards[id])
  const art = useCardArt()(card.art)
  return <>
    <button className="heistLink" data-preview={art} aria-label={t('Inspect') + ' ' + card.title}
      aria-haspopup="dialog" onClick={() => show(true)}>
      {note && <span>{t(note)}</span>}{card.type === 'identity' ? identityName(card.title) : title(id, localize)}
    </button>
    {detail && <Modal wide label={card.title} close={() => show(false)}>
      <Details card={card}>{id === 'cacophony' && <SabotageTip />}</Details>
    </Modal>}
  </>
}

export function Kit({ id, h }: { id: string; h?: Heist }) {
  const { t } = useLanguage()
  const kit = kitFor(h ?? { edition: heistEdition }, id)
  const local = factionSupport(id, factionOf(h?.runner ?? 'criminal'))
  return <>
    <p>{t(kit.plan)}</p>
    {!h && local ? <>
      <p>{t('One shared support card and one from your faction.')}</p>
      <div className="heistLinks">
        <CardLink id={kit.support[0]} note="All Runners" />
        {factions.map(f => <CardLink key={f} id={factionSupport(id, f)} note={names[f]} />)}
      </div>
    </> : <div className="heistLinks">{kit.support.map(s => <CardLink key={s} id={s}
      note={s === local ? names[factionOf(h?.runner ?? 'criminal')] : 'Support'} />)}</div>}
  </>
}

export function HeistCard({ id, note, tip = tips[id] ?? kits[id]?.plan, select, selected, unlock, preview, pending, h, slot }: {
  id: string; note?: string; tip?: string; select?: () => void; selected?: boolean
  unlock?: string; preview?: boolean; pending?: boolean; h?: Heist
  slot?: HeistSlot
}) {
  const { card, t } = useLanguage()
  const [inspect, show] = useState(false)
  const c = card(cards[id])
  const art = useCardArt()(c.art)
  const read = () => show(true)
  return <div className="heistCard" data-selected={selected || undefined} data-pending={pending || undefined}>
    <button className="heistPick" data-preview={select ? undefined : art} onClick={e => {
      if (slot && select) handoff(e.currentTarget.querySelector('.heistArt'), art, slot)
      if (select) select()
      else read()
    }}
      aria-label={select ? c.title : t('Inspect') + ' ' + c.title}
      aria-description={[note && t(note), tip && t(tip)].filter(Boolean).join('. ')}
      aria-pressed={select && selected} aria-haspopup={select ? undefined : 'dialog'}>
      <span className="heistArt" style={{ backgroundImage: 'url(' + art + ')' }} />
      <span className="heistCaption">
        {note && <small>{t(note)}</small>}
        <strong>{title(id, card)}</strong>
        {!preview && tip && <span>{t(tip)}</span>}
      </span>
      {selected && <span className="heistChosen"><Glyph name="check" /></span>}
    </button>
    {select && <button className="heistRead" data-preview={art} aria-label={t('Inspect') + ' ' + c.title} aria-haspopup="dialog" onClick={read}>
      <Glyph name="info" />
    </button>}
    {inspect && <HeistDetails id={id} unlock={unlock} h={h} close={() => show(false)} />}
  </div>
}

export function HeistDetails({ id, unlock, h, close }: {
  id: string; unlock?: string; h?: Heist; close: () => void
}) {
  const { card, t } = useLanguage()
  return <Modal wide label={card(cards[id]).title} close={close}>
    <Details card={cards[id]}>
      {id === 'cacophony' && <SabotageTip />}
      {unlock && <section className="futureKit">
        <small>{unlock === id ? t('As your signature') : t('Future signature') + ' · ' + title(unlock, card)}</small>
        <Kit id={unlock} h={h} />
      </section>}
    </Details>
  </Modal>
}
