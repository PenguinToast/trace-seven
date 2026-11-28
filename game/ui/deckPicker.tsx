import { adaptiveLevel, difficulty, skillLabels } from '../protocol.ts'
import type { Side } from '../types.ts'
import { cardMentions } from './cards/cardMentions.tsx'
import { useState } from 'react'
import { cards, formats, fixedList, deckStats, validate, type Deck } from '../catalog.ts'
import { library, sparring, sparringSets } from '../lists.ts'
import { Glyph } from './icons.tsx'
import { FormatLabel } from './formatRules.tsx'
import { Details, identityName, Modal } from './shared.tsx'
import { LessonText } from './table/LessonText.tsx'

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
export const faction = (deck: Deck) => factions[cards[deck.identity].faction]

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

function DeckOptions({
  lists,
  showIdentity = true,
}: {
  lists: Library
  showIdentity?: boolean
}) {
  const groups = new Map<string, [string, Deck][]>([
    ['Saved decks', []],
    ['Teaching decks', []],
    [sparringLabels.faction, []],
    [sparringLabels.advanced, []],
  ])
  for (const [k, v] of Object.entries(lists)) {
    const tier = sparringSet(k)
    const group = !library[k]
      ? 'Saved decks'
      : tier
      ? sparringLabels[tier]
      : fixedList(v.format)
      ? 'Teaching decks'
      : formats[v.format]
    if (!groups.has(group)) groups.set(group, [])
    groups.get(group)!.push([k, v])
  }
  return Array.from(groups, ([group, entries]) =>
    entries.length ? (
      <optgroup key={group} label={group}>
        {entries.map(([k, v]) => {
          const invalid = !library[k] && validate(v).length > 0
          return (
            <option key={k} value={k} disabled={invalid}>
              {sparring[k] && faction(v) + ' · '}
              {v.name}
              {showIdentity && !sparring[k] && cards[v.identity] && ' · ' + identityName(cards[v.identity].title)}
              {invalid && ' · Needs edits'}
            </option>
          )
        })}
      </optgroup>
    ) : null,
  )
}

export function Selector({
  lists,
  deck,
  select,
  caption = 'Your deck',
  showIdentity = true,
}: {
  lists: Library
  deck: string
  select: (id: string) => void
  caption?: string
  showIdentity?: boolean
}) {
  return (
    <>
      <label>
        {caption}
        <select value={deck} onChange={(e) => select(e.target.value)}>
          {!deck && <option value="">Select a deck</option>}
          <DeckOptions lists={lists} showIdentity={showIdentity} />
        </select>
      </label>
      {lists[deck] && <InspectDeck id={deck} deck={lists[deck]} />}
    </>
  )
}

export function SparringSeat({
  id,
  opponent = false,
  select,
}: {
  id: string
  opponent?: boolean
  select: (id: string) => void
}) {
  const deck = library[id]
  const identity = cards[deck.identity]
  const caption = opponent ? 'AI opponent' : 'Your deck'
  return (
    <article className={deck.side}>
      <small>{opponent ? 'AI opponent · How to face it' : 'Your deck · Game plan'}</small>
      <div className="segments factions" role="group" aria-label={caption}>
        {Object.entries(sparringSets[sparringSet(id)!])
          .filter(([, d]) => d.side === deck.side)
          .map(([k, d]) => (
            <button key={k} aria-pressed={id === k} onClick={() => select(k)}>
              {faction(d)}
            </button>
          ))}
      </div>
      <div className="spar-intro">
        <img src={identity.art} alt={identity.title} data-preview={identity.art} />
        <div>
          <small>{identityName(identity.title)}</small>
          <h2>{deck.name}</h2>
          <p><LessonText>{opponent ? sparring[id].counter : deck.plan ?? ''}</LessonText></p>
          <InspectDeck id={id} deck={deck} />
        </div>
      </div>
    </article>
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
      {caption}
      <select value={value} onChange={(e) => change(+e.target.value)}>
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
