import { useLanguage } from './i18n/language.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useState } from 'react'
import { cards, fixedList, validate } from '../catalog.ts'
import { library, skirmishOpponents, sparringSets } from '../lists.ts'
import { adaptiveLevel, sides, rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import { faction, filterDecks, Level, sparringSet, sparringLabels, type Library, type SparringSet } from './deckPicker.tsx'
import type { Navigation } from './navigation.ts'
import { Glyph, Icon } from './icons.tsx'
import { points } from './formatRules.tsx'
import { ChangeDeck, DeckPreview } from './playDecks.tsx'
import { sideName } from './playerName.ts'
import { statText } from './table/keywordText.tsx'
import { LessonText } from './table/LessonText.tsx'
import { useStored } from './storage.ts'

// Switching sets keeps both factions, even after swapping seats.
function sparringDeck(side: Side, set: SparringSet = 'faction', identity?: string) {
  const options = Object.entries(sparringSets[set]).filter(([, d]) => d.side === side)
  const faction = identity && cards[identity]?.faction
  return (options.find(([, d]) => cards[d.identity].faction === faction) ?? options[0])[0]
}

function SeatDetails({ caption }: { caption: string }) {
  const { t } = useLanguage()
  const [open, expand] = useState(false)
  return <button className="seatDetails bare" aria-expanded={open} aria-label={t('{0} details', { 0: caption })}
    onClick={() => expand(!open)}>
    <Glyph name="chevron" />{t(open ? 'Hide details' : 'Deck details')}
  </button>
}

export function Practice({ all, solo, initial, online }: {
  all: Library; solo: Navigation['solo']; initial: string; online: boolean
}) {
  const { t, locale } = useLanguage()
  const [dealing, deal] = useState(false)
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
        <h1>{t('Skirmish')}</h1>
        <ChoiceGroup value={side} className="segments" role="group" aria-label={t('Your side')}>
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
              {t(sideName(s))}
            </button>
          ))}
        </ChoiceGroup>
      </header>
      <ChoiceGroup value={spar} className="deck-modes" role="group" aria-label={t('Deck selection')}>
        <ChangeDeck {...own} all />
        {(['faction', 'advanced'] as const).map(set => <button
          key={set}
          aria-pressed={spar === set}
          onClick={() => {
            setDeck(sparringDeck(side, set, deck.identity))
            setEnemy(sparringDeck(rival(side), set, bots[against].identity))
          }}
        >
          {t(sparringLabels[set])}
        </button>)}
      </ChoiceGroup>
      {key !== selection.id && <p role="status">{t('Your saved deck')} {selected ? t('needs edits') : t('was deleted')}. {t(deck.name)} {t('is selected.')}</p>}
      {enemy && !all[enemy] && <p role="status">{t('The opponent’s saved deck was deleted.')} {library[against] ? t(bots[against].name) : bots[against].name} {t('is selected.')}</p>}
      <div className="duel matchSeats">
        {[key, against].map((id, i) => {
          const d = all[id]
          const select = i ? setEnemy : setDeck
          const caption = t(i ? 'AI opponent' : 'Your deck')
          return <section key={i ? 'ai' : 'player'} className={'deckSeat ' + d.side} aria-label={caption}>
            <div className="seatHeading">
              <small>{caption} · {t(sideName(d.side))}</small>
              {!i ? <ChangeDeck {...own} /> : !fixedList(d.format) &&
                <ChangeDeck side={d.side} selected={id} lists={bots} opponent choose={setEnemy} />}
            </div>
            {spar && <ChoiceGroup value={id} className="segments factions" role="group" aria-label={t('{0} faction', { 0: caption })}>
              {Object.entries(sparringSets[spar]).filter(([, list]) => list.side === d.side)
                .map(([k, list]) => <button key={k} aria-pressed={id === k}
                  onClick={() => select(k)}>{t(faction(list))}</button>)}
            </ChoiceGroup>}
            <SeatDetails caption={caption} />
            <DeckPreview key={id} id={id} deck={d} opponent={!!i} />
          </section>
        })}
      </div>
      {spar && <p>{locale === 'en' ? <>{t('Play to 7')} <LessonText>agenda points</LessonText>.</> : statText(t('Play to 7 agenda points.'), 'Agenda points')}
        {' '}{t(spar === 'faction'
        ? 'Built from System Gateway and Elevation. Also legal in Startup.'
        : 'Practice timing and card combinations.')}</p>}
      {fixedList(deck.format) && (
        <p>{t('Teaching decks come in pairs. Play to')} <LessonText>{points(deck.format)}</LessonText>.</p>
      )}
      {deck.format !== bots[against].format && <p>{t('Skirmish checks each deck against its own format. Play to 7 agenda points.')}</p>}
      <div className="row practice-start">
        <Level value={level} change={setLevel} skirmish />
        <button className="primary" disabled={!online || dealing} onClick={async () => {
          deal(true)
          try {
            await solo({ deck, enemy: bots[against] === library[against] ? against : bots[against], side, level })
          } finally {
            deal(false)
          }
        }}>
          {!online ? t('Connecting…') : dealing ? t('Dealing…') : <>{t('Start match')} <Icon name="arrow" /></>}
        </button>
      </div>
    </section>
  )
}
