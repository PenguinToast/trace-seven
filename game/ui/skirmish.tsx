import { DisabledButton } from './DisabledButton.tsx'
import { pending } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useMemo, useState } from 'react'
import { cards, fixedList, deckIssues } from '../catalog.ts'
import { editionDecks, library, skirmishOpponents, sparringSets } from '../lists.ts'
import { adaptiveLevel, sides, rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import { faction, filterDecks, Level, sparringSet, sparringLabels, type Library, type SparringSet } from './deckPicker.tsx'
import type { Navigation } from './navigation.ts'
import { Icon } from './icons.tsx'
import { FormatPicker, points } from './formatRules.tsx'
import { chosenFormat, type RuleChoice } from '../ruleChoice.ts'
import { useRuleChoices } from './useRuleChoices.ts'
import { practicePair, practiceRules, practiceSets, type PracticeWorkshop } from './practiceRules.ts'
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

export function Practice({ all, solo, initial, online, workshop, resume }: {
  all: Library; solo: Navigation['solo']; initial: string; online: boolean
  workshop: (setup?: PracticeWorkshop) => void; resume?: PracticeWorkshop
}) {
  const { t, translate } = useLanguage()
  const [dealing, deal] = useState(false)
  const { skirmishChoice, setSkirmishChoice } = useRuleChoices()
  const [choice, selectRules] = useState(() => resume?.choice ?? practiceRules(all, initial, skirmishChoice))
  const [remember, setRemember] = useState(resume?.remember ?? !initial)
  const format = choice ? chosenFormat(choice) : undefined
  const preset = format && fixedList(format) ? format : undefined
  const [selection, choose] = useState(() => {
    if (resume) return { key: resume.key, enemy: resume.enemy, side: resume.side }
    const key = initial || sparringDeck('runner')
    const deck = all[key]
    const side = deck?.side ?? 'runner'
    const options = deck && !fixedList(deck.format) && !sparringSet(key)
      ? skirmishOpponents(all, deck) : {}
    const enemy = Object.keys(options).find(k => options[k].format === deck.format)
      ?? sparringDeck(rival(side), sparringSet(key))
    const pair = practicePair(all, { key, side, enemy }, choice)
    return initial ? { ...pair, key } : pair
  })
  function changeRules(next: RuleChoice | null) {
    selectRules(next)
    choose(practicePair(all, selection, next))
    setRemember(true)
  }
  const { side, enemy } = selection
  const key = preset && all[selection.key]?.format !== preset ? preset + '-' + side : selection.key
  const setDeck = (key: string) => choose(prev => ({ ...prev, key }))
  const setEnemy = (enemy: string) => choose(prev => ({ ...prev, enemy }))
  // Keep both IDs across profile sync. Only a teaching pair has a compulsory
  // opponent. Switching back to constructed play restores the chosen AI.
  const lists = useMemo(() => editionDecks(all, side, format), [all, side, format])
  const deck = lists[key]
  const fixed = deck && fixedList(deck.format)
  const against = fixed ? deck.format + '-' + rival(side) : enemy
  const bots = useMemo(() => format ? editionDecks(all, rival(side), format)
    : filterDecks(all, rival(side), d => !fixedList(d.format)), [all, side, format])
  const bot = fixed ? all[against] : bots[against]
  const issues = useMemo(() => [deck, bot].map(d => d ? deckIssues(d) : []), [deck, bot])
  const missing = (id: string) => t(all[id] ? 'This deck changed elsewhere.' : 'This deck was deleted elsewhere.')
  const unavailable = !deck ? missing(key) : !bot ? missing(against)
    : issues[0].length ? translate(issues[0][0]) : issues[1].length ? translate(issues[1][0]) : ''
  const [preferred, setLevel] = useStored('skirmish-level', 1)
  const level = Number.isInteger(preferred) && preferred >= 0 && preferred <= adaptiveLevel ? preferred : 1
  const sets = useMemo(() => practiceSets(format), [format])
  const spar = sets.find(set => set === sparringSet(key) && set === sparringSet(against))
  function editSeat(seat: Side) {
    workshop(choice ? { ...selection, seat, choice, remember } : undefined)
  }
  const own = { side, format, workshop: () => editSeat(side), selected: key, lists, choose: setDeck }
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
                choose(preset ? { side: s, key: enemy, enemy: selection.key }
                  : { side: s, key: against, enemy: fixed ? sparringDeck(side) : key })
              }}
            >
              <Icon name={s} />
              {t(sideName(s))}
            </button>
          ))}
        </ChoiceGroup>
      </header>
      <FormatPicker choice={choice} onChange={changeRules} allowOwn includeFixed />
      {sets.length > 0 && <ChoiceGroup value={spar} className="deck-modes" role="group" aria-label={t('Deck selection')}>
        <ChangeDeck {...own} all />
        {sets.map(set => <button
          key={set}
          aria-pressed={spar === set}
          onClick={() => {
            setDeck(sparringDeck(side, set, deck?.identity))
            setEnemy(sparringDeck(rival(side), set, bot?.identity))
          }}
        >
          {t(sparringLabels[set])}
        </button>)}
      </ChoiceGroup>}
      <div className="duel matchSeats">
        {[key, against].map((id, i) => {
          const seat = i ? rival(side) : side
          const d = i ? bot : deck
          const select = i ? setEnemy : setDeck
          const caption = t(i ? 'AI opponent' : 'Your deck')
          const change = i ? fixed ? undefined :
            { side: seat, format, selected: id, lists: bots, opponent: true, choose: setEnemy, workshop: () => editSeat(seat) }
            : preset ? undefined : own
          const heading = caption + ' · ' + t(sideName(seat))
          const factions = spar && <ChoiceGroup value={id} className="segments factions" role="group" aria-label={t('{0} faction', { 0: caption })}>
            {Object.entries(sparringSets[spar]).filter(([, list]) => list.side === seat)
              .map(([k, list]) => <button key={k} aria-pressed={id === k}
                onClick={() => select(k)}>{t(faction(list))}</button>)}
          </ChoiceGroup>
          return <section key={i ? 'ai' : 'player'} className={'deckSeat ' + seat} aria-label={caption}>
            {d ? <DeckPreview id={id} deck={d} opponent={!!i} sharedRules={!!format} issues={issues[i]}
              seat={{ caption: heading, change, factions }} />
              : <>
                <div className="seatHeading"><small>{heading}</small>{change && <ChangeDeck {...change} />}</div>
                <p role="status">{missing(id)} {t('Choose a new deck.')}</p>
              </>}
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
            // Sending the bot's key would reload its original edition.
            await solo({ deck, enemy: bot === library[against] ? against : bot, side, level })
            if (remember) setSkirmishChoice(choice)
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
