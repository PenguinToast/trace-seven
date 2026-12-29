import { DisabledButton } from './DisabledButton.tsx'
import { DomRecovery } from './DomRecovery.tsx'
import { pending } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useMemo, useState } from 'react'
import { deckIssues, formatSpec } from '../catalog.ts'
import { rebootRatings, sparringSet, sparringSets } from '../lists.ts'
import { levels, neuralLevel, sides, rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import { faction, Level, sparringLabels, type Library } from './deckPicker.tsx'
import type { Navigation } from './navigation.ts'
import { Icon } from './icons.tsx'
import { FormatPicker, points } from './formatRules.tsx'
import { chosenFormat, type RuleChoice } from '../ruleChoice.ts'
import { useRuleChoices } from './useRuleChoices.ts'
import { initialPracticePair, practicePair, practiceRules, practiceSeats, practiceSets, sparringDeck, type PracticeWorkshop } from './practiceRules.ts'
import { ChangeDeck, DeckPreview } from './playDecks.tsx'
import { sideName } from './playerName.ts'
import { LessonText } from './table/LessonText.tsx'
import { useStored } from './storage.ts'
import { useDeckOrganization, useRecentDeck } from './useDeckOrganization.ts'

export function Practice({ all, solo, initial, online, neural, workshop, resume }: {
  all: Library; solo: Navigation['solo']; initial: string; online: boolean; neural: boolean
  workshop: (setup?: PracticeWorkshop) => void; resume?: PracticeWorkshop
}) {
  const [dealing, deal] = useState(false)
  const [org] = useDeckOrganization()
  const rememberDeck = useRecentDeck()
  const { skirmishChoice, setSkirmishChoice } = useRuleChoices()
  const [choice, selectRules] = useState(() => resume?.choice ?? practiceRules(all, initial, skirmishChoice, org))
  const [remember, setRemember] = useState(resume?.remember ?? !initial)
  const format = choice ? chosenFormat(choice) : undefined
  const { t, translate } = useLanguage(format)
  const [selection, choose] = useState(() => {
    if (resume) return { key: resume.key, enemy: resume.enemy, side: resume.side }
    return initialPracticePair(all, choice, initial, org)
  })
  function changeRules(next: RuleChoice | null) {
    selectRules(next)
    choose(practicePair(all, selection, next, org, format))
    setRemember(true)
  }
  const { side } = selection
  const { preset, key, against, fixed, lists, bots, deck, bot, swapped, request } =
    useMemo(() => practiceSeats(all, selection, format), [all, selection, format])
  const setDeck = (key: string) => choose(prev => ({ ...prev, key }))
  const setEnemy = (enemy: string) => choose(prev => ({ ...prev, enemy }))
  const issues = useMemo(() => [deck, bot].map(d => d ? deckIssues(d) : []), [deck, bot])
  const missing = (id: string) => t(all[id] ? 'This deck changed elsewhere.' : 'This deck was deleted elsewhere.')
  const unavailable = !deck ? missing(key) : !bot ? missing(against)
    : issues[0].length ? translate(issues[0][0]) : issues[1].length ? translate(issues[1][0]) : ''
  const [preferred, setLevel] = useStored('skirmish-level', 1)
  const level = preferred === neuralLevel && neural ? neuralLevel
    : Number.isInteger(preferred) && preferred >= 0 && preferred < levels.length ? preferred : 1
  const sets = useMemo(() => practiceSets(format), [format])
  const reboot = !!format && formatSpec(format)?.pool.family === 'reboot'
  const spar = sets.find(set => set === sparringSet(key) && set === sparringSet(against))
  function editSeat(seat: Side) {
    workshop(choice ? { ...selection, seat, choice, remember } : undefined)
  }
  const own = { side, format, workshop: () => editSeat(side), selected: key, lists, choose: setDeck }
  const setup = (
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
                choose(swapped)
              }}
            >
              <Icon name={s} />
              {t(sideName(s))}
            </button>
          ))}
        </ChoiceGroup>
      </header>
      <FormatPicker choice={choice} onChange={changeRules} allowOwn includeFixed />
      {(reboot || sets.length > 0) && <ChoiceGroup value={spar} className="deck-modes" role="group" aria-label={t('Deck selection')}>
        <ChangeDeck {...own} all />
        {reboot && <ChangeDeck {...own} all initialGroup="preconstructed" />}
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
          const picker = i ? fixed ? undefined :
            { side: seat, format, selected: id, lists: bots, opponent: true, choose: setEnemy, workshop: () => editSeat(seat) }
            : preset ? undefined : own
          const change = picker && reboot && rebootRatings[id] ?
            { ...picker, initialGroup: 'preconstructed' as const } : picker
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
        <Level value={level} change={setLevel} skirmish neural={neural} />
        {unavailable ? <DisabledButton className="primary" label={t('Start match')} reason={unavailable}>
          {t('Start match')} <Icon name="arrow" />
        </DisabledButton> : <button className="primary" disabled={pending(!online || dealing)} onClick={async () => {
          if (!deck || !bot) return
          deal(true)
          try {
            await solo({ ...request, level })
            rememberDeck(key)
            if (remember) setSkirmishChoice(choice)
          } finally {
            deal(false)
          }
        }}>
          <span>{!online ? t('Connecting…') : dealing ? t('Dealing…') : t('Start match')}</span>
          {online && !dealing && <Icon name="arrow" />}
        </button>}
      </div>
    </section>
  )
  // A repair replaces the controls, never the selected decks or the pending deal.
  return <DomRecovery retry={t('Try again')}>{setup}</DomRecovery>
}
