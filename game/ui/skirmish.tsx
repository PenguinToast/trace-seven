import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useState } from 'react'
import { cards, fixedList, validate } from '../catalog.ts'
import { library, skirmishOpponents, sparringSets } from '../lists.ts'
import { adaptiveLevel, sides, rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import { faction, filterDecks, Level, sparringSet, sparringLabels, type Library, type SparringSet } from './deckPicker.tsx'
import type { StartSolo } from './navigation.ts'
import { Icon } from './icons.tsx'
import { points } from './formatRules.tsx'
import { ChangeDeck, DeckPreview } from './playDecks.tsx'
import { sideName } from './playerName.ts'
import { LessonText } from './table/LessonText.tsx'
import { useStored } from './storage.ts'

// Switching sets keeps both factions, even after swapping seats.
function sparringDeck(side: Side, set: SparringSet = 'faction', identity?: string) {
  const options = Object.entries(sparringSets[set]).filter(([, d]) => d.side === side)
  const faction = identity && cards[identity]?.faction
  return (options.find(([, d]) => cards[d.identity].faction === faction) ?? options[0])[0]
}

export function Practice({ all, solo, initial }: { all: Library; solo: StartSolo; initial: string }) {
  const [selection, choose] = useState(() => {
    const id = all[initial] && !validate(all[initial]).length ? initial : sparringDeck('runner')
    return { id, side: all[id].side }
  })
  const setDeck = (id: string) => choose({ id, side: all[id].side })
  // A profile update can remove the selected deck or make it unplayable.
  const selected = all[selection.id]
  const key = selected && !validate(selected).length ? selection.id : sparringDeck(selection.side)
  const [enemy, setEnemy] = useState('')
  const [preferred, setLevel] = useStored('skirmish-level', 1)
  const level = Number.isInteger(preferred) && preferred >= 0 && preferred <= adaptiveLevel ? preferred : 1
  const deck = all[key]
  const { side } = deck
  const bots = skirmishOpponents(all, deck)
  const against = bots[enemy]
    ? enemy
    : sparringSet(key)
    ? sparringDeck(rival(side), sparringSet(key))
    : Object.keys(bots).find((k) => bots[k].format === deck.format) ?? Object.keys(bots)[0]
  const spar = sparringSet(key) === sparringSet(against) ? sparringSet(key) : undefined
  const own = {
    side, selected: key, lists: filterDecks(all, side),
    choose: (next: string) => {
      if (!fixedList(deck.format)) setEnemy(against)
      setDeck(next)
    },
  }
  return (
    <section className="practice sheet">
      <header className="row">
        <h1>Skirmish</h1>
        <ChoiceGroup value={side} className="segments" role="group" aria-label="Your side">
          {sides.map((s) => (
            <button
              key={s}
              className={s}
              aria-pressed={side === s}
              onClick={() => {
                if (s === side) return
                setEnemy(key)
                setDeck(against)
              }}
            >
              <Icon name={s} />
              {s}
            </button>
          ))}
        </ChoiceGroup>
      </header>
      <ChoiceGroup value={spar} className="deck-modes" role="group" aria-label="Deck selection">
        <ChangeDeck {...own} all />
        {(['faction', 'advanced'] as const).map(set => <button
          key={set}
          aria-pressed={spar === set}
          onClick={() => {
            setDeck(sparringDeck(side, set, deck.identity))
            setEnemy(sparringDeck(rival(side), set, bots[against].identity))
          }}
        >
          {sparringLabels[set]}
        </button>)}
      </ChoiceGroup>
      {key !== selection.id && <p role="status">Your saved deck {selected ? 'needs edits' : 'was deleted'}. {deck.name} is selected.</p>}
      {enemy && !all[enemy] && <p role="status">The opponent’s saved deck was deleted. {bots[against].name} is selected.</p>}
      <div className="duel matchSeats">
        {[key, against].map((id, i) => {
          const d = all[id]
          const select = i ? setEnemy : setDeck
          const caption = i ? 'AI opponent' : 'Your deck'
          return <section key={i ? 'ai' : 'player'} className={'deckSeat ' + d.side} aria-label={caption}>
            <div className="seatHeading">
              <small>{caption} · {sideName(d.side)}</small>
              {!i ? <ChangeDeck {...own} /> : !fixedList(d.format) &&
                <ChangeDeck side={d.side} selected={id} lists={bots} opponent choose={setEnemy} />}
            </div>
            {spar && <ChoiceGroup value={id} className="segments factions" role="group" aria-label={caption + ' faction'}>
              {Object.entries(sparringSets[spar]).filter(([, list]) => list.side === d.side)
                .map(([k, list]) => <button key={k} aria-pressed={id === k}
                  onClick={() => select(k)}>{faction(list)}</button>)}
            </ChoiceGroup>}
            <DeckPreview key={id} id={id} deck={d} opponent={!!i} />
          </section>
        })}
      </div>
      {spar && <p>Play to 7 <LessonText>agenda points</LessonText>. {spar === 'faction'
        ? 'Built from System Gateway and Elevation. Also legal in Startup.'
        : 'Practice timing and card combinations.'}</p>}
      {fixedList(deck.format) && (
        <p>Teaching decks come in pairs. Play to <LessonText>{points(deck.format)}</LessonText>.</p>
      )}
      {deck.format !== bots[against].format && <p>Skirmish checks each deck against its own format. Play to 7 agenda points.</p>}
      <div className="row practice-start">
        <Level value={level} change={setLevel} />
        <button
          className="primary"
          onClick={() =>
            solo({ deck, enemy: bots[against] === library[against] ? against : bots[against], side, level })
          }
        >
          Start match <Icon name="arrow" />
        </button>
      </div>
    </section>
  )
}
