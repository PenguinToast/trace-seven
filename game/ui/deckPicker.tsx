import { catalogKey } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import type { Language } from './i18n/translator.ts'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { adaptiveLevel, difficulty, skillLabels } from '../protocol.ts'
import type { Side } from '../types.ts'
import { factionName } from './cards/labels.ts'
import { cardMentions } from './cards/cardMentions.tsx'
import { useId, useState } from 'react'
import { cards, deckStats, fixedList, type Deck } from '../catalog.ts'
import worlds from '../data/worlds.json' with { type: 'json' }
import { historicalDecks, library, sparring, sparringSet } from '../lists.ts'
import { Glyph } from './icons.tsx'
import { FormatLabel } from './formatRules.tsx'
import { Details, Modal } from './shared.tsx'
import { Readout } from './table/Readout.tsx'

export type Library = Record<string, Deck>
export const sparringLabels = {
  faction: 'Faction sparring', advanced: 'Advanced sparring', eternal: 'Faction sparring',
} as const

export const deckGroups = {
  saved: 'Saved', faction: sparringLabels.faction, advanced: sparringLabels.advanced, worlds: 'Worlds', historical: 'Historical Standard',
  teaching: 'Teaching', other: 'Other',
} as const
export type DeckGroup = keyof typeof deckGroups
export const deckGroupOrder = Object.keys(deckGroups) as DeckGroup[]

export function deckGroup(id: string): DeckGroup {
  if (!library[id]) return 'saved'
  if (Object.hasOwn(worlds, id)) return 'worlds'
  if (historicalDecks[id]) return 'historical'
  if (fixedList(library[id].format)) return 'teaching'
  const set = sparringSet(id)
  return set === 'eternal' ? 'faction' : set ?? 'other'
}

export { factions } from './cards/labels.ts'
export const faction = (deck: Deck) => factionName(cards[deck.identity].faction)

// A saved copy may still have its preset strategy. Only translate the
// shipped prose, including references to the identity and other decks.
const presetPlans = new Set(Object.values(library).map(deck => deck.plan))
export function deckPlan(plan: string, { t, names }: Language) {
  return presetPlans.has(plan) ? names(t(catalogKey(plan))) : plan
}

export function DeckList({ deck: d, guideKey }: { deck: Deck; guideKey?: string }) {
  const language = useLanguage()
  const { t, card, quantity, names } = language
  const [info, set] = useState('')
  const tier = guideKey && sparringSet(guideKey)
  const guide = guideKey && sparring[guideKey]
  const mention = cardMentions(Object.keys(d.cards), set, language)
  const preset = guideKey && library[guideKey]
  return (
    <div className={'deck-list ' + d.side}>
      {tier && <small>{t(sparringLabels[tier])} · {t(faction(d))}</small>}
      <h2>{preset ? t(catalogKey(d.name)) : d.name}</h2>
      {d.plan && <p>{mention(deckPlan(d.plan, language))}</p>}
      {guide && (
        <div className="deck-guide">
          <small>{t('Opening hand')}</small>
          <p>{mention(names(t(catalogKey(guide.opening))))}</p>
          <small>{t('Keep in mind')}</small>
          <p>{mention(names(t(catalogKey(guide.watch))))}</p>
        </div>
      )}
      <small>
        {quantity(deckStats(d).size, 'card')} · <FormatLabel format={d.format} />
      </small>
      <div className="list">
        {[d.identity, ...Object.keys(d.cards)].map((k) => (
          <button key={k} data-preview={cards[k].art} onClick={() => set(k)}>
            <b>{d.cards[k] ?? <span role="img" aria-label={t('Identity')}><Glyph name="diamond" /></span>}</b>
            {card(cards[k]).title}
          </button>
        ))}
      </div>
      {info && (
        <Modal close={() => set('')} wide>
          <Details card={cards[info]} />
        </Modal>
      )}
    </div>
  )
}

export function InspectDeck({ id, deck, compact }: { id: string; deck: Deck; compact?: boolean }) {
  const { t, quantity } = useLanguage()
  const [open, set] = useState(false)
  const name = library[id] ? t(catalogKey(deck.name)) : deck.name
  const action = sparring[id] ? t('Guide & decklist') : t('Inspect') + ' ' + quantity(deckStats(deck).size, 'card')
  return (
    <>
      <button className="bare deck-inspect" onClick={() => set(true)} aria-haspopup="dialog"
        aria-label={compact ? action + ' · ' + name : undefined} title={compact ? action : undefined}>
        {compact ? <Glyph name="guide" /> : <>{action} <Glyph name="launch" /></>}
      </button>
      {open && (
        <Modal label={name} close={() => set(false)}>
          <DeckList deck={deck} guideKey={id} />
        </Modal>
      )}
    </>
  )
}

export const skillName = (i: number) => i === adaptiveLevel ? difficulty[i] : skillLabels[i]
const plans = ['Apprentice reacts', 'Operator sets up plays', 'Architect plans ahead'] as const

export function Level({ value, change, skirmish }: { value: number; change: (n: number) => void; skirmish?: boolean }) {
  const { t } = useLanguage()
  const id = useId()
  return <div className="skillPicker">
    <div className="skillHeading">
      <strong id={id}>{t('Opponent skill')}</strong>
      <span role="status">
        {value === adaptiveLevel
          ? <Readout className="bare skillHelp" label={t('How Adaptive works')}
              aria-label={t('Adjusts to your moves. How Adaptive works')}
              help="Your first game on each side starts at Medium. Your moves can change the difficulty between turns. A + marks a half step up. Adaptive Skirmish results shape your starting level for Corp and Runner separately. The opponent can’t see your hidden cards.">
              {t('Adjusts to your moves')} <Glyph name="info" />
            </Readout>
          : t(skirmish && value === 2 ? 'Knows your decklist' : plans[value])}
      </span>
    </div>
    <ChoiceGroup value={value} className="skillOptions" role="radiogroup" aria-labelledby={id}>
      {difficulty.map((name, i) => <label key={name}>
        <input type="radio" name={id} value={i} checked={value === i} onChange={() => change(i)} />
        {t(skillName(i))}
      </label>)}
    </ChoiceGroup>
  </div>
}

export const filterDecks = (lists: Library, side: Side, test: (d: Deck) => boolean = () => true) =>
  Object.fromEntries(Object.entries(lists).filter(([, d]) => d.side === side && test(d)))
