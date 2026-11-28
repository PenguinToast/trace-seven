import { useState } from 'react'
import { cards, fixedList, validate } from '../catalog.ts'
import { library, skirmishOpponents, sparring } from '../lists.ts'
import { sides, rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import { filterDecks, Level, Selector, SparringSeat, type Library } from './deckPicker.tsx'
import type { StartSolo } from './navigation.ts'
import { Icon } from './icons.tsx'
import { FormatLabel, points } from './formatRules.tsx'
import { identityName } from './shared.tsx'
import { LessonText } from './table/LessonText.tsx'

const firstSparringDeck = (side: Side) => Object.keys(sparring).find((k) => sparring[k].side === side)!

export function Practice({ all, solo, initial }: { all: Library; solo: StartSolo; initial: string }) {
  const [selection, choose] = useState(() => {
    const id = all[initial] && !validate(all[initial]).length ? initial : firstSparringDeck('runner')
    return { id, side: all[id].side }
  })
  const setDeck = (id: string) => choose({ id, side: all[id].side })
  // A profile update can remove the selected deck or make it unplayable.
  const selected = all[selection.id]
  const key = selected && !validate(selected).length ? selection.id : firstSparringDeck(selection.side)
  const [enemy, setEnemy] = useState('')
  const [level, setLevel] = useState(1)
  const [spar, setSpar] = useState(!!sparring[key])
  const deck = all[key]
  const { side } = deck
  const bots = skirmishOpponents(all, deck)
  const against = bots[enemy]
    ? enemy
    : sparring[key]
    ? firstSparringDeck(rival(side))
    : Object.keys(bots).find((k) => bots[k].format === deck.format) ?? Object.keys(bots)[0]
  return (
    <section className="practice sheet">
      <header className="row">
        <div>
          <small>Single player</small>
          <h1>Skirmish</h1>
        </div>
        <div className="segments" role="group" aria-label="Your side">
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
        </div>
      </header>
      <div className="deck-modes" role="group" aria-label="Deck selection">
        <button aria-pressed={!spar} onClick={() => setSpar(false)}>
          All decks
        </button>
        <button
          aria-pressed={spar}
          onClick={() => {
            setDeck(sparring[key] ? key : firstSparringDeck(side))
            setEnemy(sparring[against] ? against : firstSparringDeck(rival(side)))
            setSpar(true)
          }}
        >
          Faction sparring
        </button>
      </div>
      {key !== selection.id && <p role="status">Your saved deck {selected ? 'needs edits' : 'was deleted'}. {deck.name} is selected.</p>}
      {enemy && !all[enemy] && <p role="status">The opponent’s saved deck was deleted. {bots[against].name} is selected.</p>}
      {spar ? (
        <div className="duel sparring">
          <SparringSeat id={key} select={setDeck} />
          <SparringSeat id={against} select={setEnemy} opponent />
        </div>
      ) : (
        <div className="duel skirmish">
          {[deck, bots[against]].map((d, i) => (
            <article key={d.side} className={d.side}>
              <img
                src={cards[d.identity].art}
                alt={cards[d.identity].title}
                data-preview={cards[d.identity].art}
              />
              <div>
                <small><FormatLabel format={d.format} /></small>
                <h3>{identityName(cards[d.identity].title)}</h3>
              </div>
              <Selector
                lists={i ? bots : filterDecks(all, side)}
                deck={i ? against : key}
                select={i ? setEnemy : setDeck}
                caption={i ? 'AI opponent' : 'Your deck'}
                showIdentity={false}
              />
              {d.plan && <p><LessonText>{d.plan}</LessonText></p>}
            </article>
          ))}
        </div>
      )}
      {spar && (
        <p><FormatLabel format={deck.format} /> · Play to 7 <LessonText>agenda points</LessonText>. These decks are also legal in Core Sets and Startup.</p>
      )}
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
