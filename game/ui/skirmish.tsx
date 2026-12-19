import { DisabledButton } from './DisabledButton.tsx'
import { pending } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useMemo, useState } from 'react'
import { cards, fixedList, deckIssues } from '../catalog.ts'
import { library, skirmishOpponents, sparringSets } from '../lists.ts'
import { adaptiveLevel, sides, rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import { faction, filterDecks, Level, sparringSet, sparringLabels, type Library, type SparringSet } from './deckPicker.tsx'
import type { Navigation } from './navigation.ts'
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

export function Practice({ all, solo, initial, online, workshop }: {
  all: Library; solo: Navigation['solo']; initial: string; online: boolean; workshop: () => void
}) {
  const { t, translate } = useLanguage()
  const [dealing, deal] = useState(false)
  const [selection, choose] = useState(() => {
    const key = initial || sparringDeck('runner')
    const deck = all[key]
    const side = deck?.side ?? 'runner'
    const options = deck && !fixedList(deck.format) && !sparringSet(key)
      ? skirmishOpponents(all, deck) : {}
    const enemy = Object.keys(options).find(k => options[k].format === deck.format)
      ?? sparringDeck(rival(side), sparringSet(key))
    return { key, side, enemy }
  })
  const { key, side, enemy } = selection
  const setDeck = (key: string) => choose(prev => ({ ...prev, key }))
  const setEnemy = (enemy: string) => choose(prev => ({ ...prev, enemy }))
  // Keep both IDs across profile sync. Only a teaching pair has a compulsory
  // opponent. Switching back to constructed play restores the chosen AI.
  const deck = all[key]?.side === side ? all[key] : undefined
  const fixed = deck && fixedList(deck.format)
  const against = fixed ? deck.format + '-' + rival(side) : enemy
  const bots = useMemo(() => filterDecks(all, rival(side), d => !fixedList(d.format)), [all, side])
  const bot = fixed ? all[against] : bots[against]
  const issues = useMemo(() => [deck, bot].map(d => d ? deckIssues(d) : []), [deck, bot])
  const missing = (id: string) => t(all[id] ? 'This deck changed elsewhere.' : 'This deck was deleted elsewhere.')
  const unavailable = !deck ? missing(key) : !bot ? missing(against)
    : issues[0].length ? translate(issues[0][0]) : issues[1].length ? translate(issues[1][0]) : ''
  const [preferred, setLevel] = useStored('skirmish-level', 1)
  const level = Number.isInteger(preferred) && preferred >= 0 && preferred <= adaptiveLevel ? preferred : 1
  const spar = sparringSet(key) === sparringSet(against) ? sparringSet(key) : undefined
  const own = { side, workshop, selected: key, lists: useMemo(() => filterDecks(all, side), [all, side]), choose: setDeck }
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
                choose({ side: s, key: against, enemy: fixed ? sparringDeck(side) : key })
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
            setDeck(sparringDeck(side, set, deck?.identity))
            setEnemy(sparringDeck(rival(side), set, bot?.identity))
          }}
        >
          {t(sparringLabels[set])}
        </button>)}
      </ChoiceGroup>
      <div className="duel matchSeats">
        {[key, against].map((id, i) => {
          const seat = i ? rival(side) : side
          const d = i ? bot : deck
          const select = i ? setEnemy : setDeck
          const caption = t(i ? 'AI opponent' : 'Your deck')
          return <section key={i ? 'ai' : 'player'} className={'deckSeat ' + seat} aria-label={caption}>
            <div className="seatHeading">
              <small>{caption} · {t(sideName(seat))}</small>
              {!i ? <ChangeDeck {...own} /> : !fixed &&
                <ChangeDeck side={seat} selected={id} lists={bots} opponent choose={setEnemy} workshop={workshop} />}
            </div>
            {spar && <ChoiceGroup value={id} className="segments factions" role="group" aria-label={t('{0} faction', { 0: caption })}>
              {Object.entries(sparringSets[spar]).filter(([, list]) => list.side === seat)
                .map(([k, list]) => <button key={k} aria-pressed={id === k}
                  onClick={() => select(k)}>{t(faction(list))}</button>)}
            </ChoiceGroup>}
            {d ? <DeckPreview key={id} id={id} deck={d} opponent={!!i} issues={issues[i]} />
              : <p role="status">{missing(id)} {t('Choose a new deck.')}</p>}
          </section>
        })}
      </div>
      {fixed && (
        <p>{t('Teaching decks come in pairs. Play to')} <LessonText>{points(deck.format)}</LessonText>.</p>
      )}
      {deck && bot && deck.format !== bot.format && <p><LessonText>Skirmish checks each deck against its own format. Play to 7 agenda points.</LessonText></p>}
      <div className="row practice-start">
        <Level value={level} change={setLevel} skirmish />
        {unavailable ? <DisabledButton className="primary" label={t('Start match')} reason={unavailable}>
          {t('Start match')} <Icon name="arrow" />
        </DisabledButton> : <button className="primary" disabled={pending(!online || dealing)} onClick={async () => {
          if (!deck || !bot) return
          deal(true)
          try {
            await solo({ deck, enemy: bot === library[against] ? against : bot, side, level })
          } finally {
            deal(false)
          }
        }}>
          {!online ? t('Connecting…') : dealing ? t('Dealing…') : <>{t('Start match')} <Icon name="arrow" /></>}
        </button>}
      </div>
    </section>
  )
}
