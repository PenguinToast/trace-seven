import { adaptiveLevel, difficulty, skillLabels } from '../protocol.ts'
import type { Side } from '../types.ts'
import { cardMentions } from './cards/cardMentions.tsx'
import { useState } from 'react'
import { cards, deckStats, type Deck } from '../catalog.ts'
import { sparring, sparringSets } from '../lists.ts'
import { Glyph } from './icons.tsx'
import { FormatLabel } from './formatRules.tsx'
import { Details, Modal } from './shared.tsx'

export type Library = Record<string, Deck>
export type SparringSet = keyof typeof sparringSets
export const sparringLabels = { faction: 'Faction sparring', advanced: 'Advanced sparring' }
export function sparringSet(id: string): SparringSet | undefined {
  return sparringSets.advanced[id] ? 'advanced' : sparringSets.faction[id] ? 'faction' : undefined
}

export const factions: Record<string, string> = {
  anarch: 'Anarch',
  criminal: 'Criminal',
  shaper: 'Shaper',
  haas_bioroid: 'Haas-Bioroid',
  jinteki: 'Jinteki',
  nbn: 'NBN',
  weyland_consortium: 'Weyland',
}
export const faction = (deck: Deck) => factions[cards[deck.identity].faction] ?? 'Neutral'

export function DeckList({ deck: d, guideKey }: { deck: Deck; guideKey?: string }) {
  const [info, set] = useState('')
  const tier = guideKey && sparringSet(guideKey)
  const guide = guideKey && sparring[guideKey]
  const mention = cardMentions(Object.keys(d.cards), set)
  return (
    <div className={'deck-list ' + d.side}>
      {tier && <small>{sparringLabels[tier]} · {faction(d)}</small>}
      <h2>{d.name}</h2>
      {d.plan && <p>{mention(d.plan)}</p>}
      {guide && (
        <div className="deck-guide">
          <small>Opening hand</small>
          <p>{mention(guide.opening)}</p>
          <small>Keep in mind</small>
          <p>{mention(guide.watch)}</p>
        </div>
      )}
      <small>
        {deckStats(d).size} cards · <FormatLabel format={d.format} />
      </small>
      <div className="list">
        {[d.identity, ...Object.keys(d.cards)].map((k) => (
          <button key={k} data-preview={cards[k].art} onClick={() => set(k)}>
            <b>{d.cards[k] ?? <span role="img" aria-label="Identity"><Glyph name="diamond" /></span>}</b>
            {cards[k].title}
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
  const [open, set] = useState(false)
  const action = sparring[id] ? 'Guide & decklist' : 'Inspect ' + deckStats(deck).size + ' cards'
  return (
    <>
      <button className="bare deck-inspect" onClick={() => set(true)} aria-haspopup="dialog"
        aria-label={compact ? action + ' · ' + deck.name : undefined} title={compact ? action : undefined}>
        {compact ? <Glyph name="guide" /> : <>{action} <Glyph name="launch" /></>}
      </button>
      {open && (
        <Modal label={deck.name} close={() => set(false)}>
          <DeckList deck={deck} guideKey={id} />
        </Modal>
      )}
    </>
  )
}

export function Level({
  value,
  change,
  caption = 'Opponent skill',
}: {
  value: number
  change: (n: number) => void
  caption?: string
}) {
  return (
    <label>
      <span>{caption}</span>
      <select aria-label={caption} value={value} onChange={(e) => change(+e.target.value)}>
        {difficulty.map((t, i) => (
          <option key={i} value={i}>
            {t} · {skillLabels[i]}
          </option>
        ))}
      </select>
    </label>
  )
}

export function SkillNote({ value }: { value: number }) {
  return value === adaptiveLevel && <p className="skillNote" role="status">
    Your first game on each side starts at Medium. A separate AI reviews your moves without sharing your cards.
    Difficulty can change between turns. A + marks a half step up.
    Adaptive Skirmish remembers your Corp and Runner results separately.
  </p>
}

export const filterDecks = (lists: Library, side: Side, test: (d: Deck) => boolean = () => true) =>
  Object.fromEntries(Object.entries(lists).filter(([, d]) => d.side === side && test(d)))
