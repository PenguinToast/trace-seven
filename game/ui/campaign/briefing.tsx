import { catalogKey } from '../i18n/messages.ts'
import { display } from '../i18n/slots.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { useLanguage } from '../i18n/language.tsx'
import { winCondition } from '../../outcomes.ts'
import { cards, fixedList, validate } from '../../catalog.ts'
import { library as decks } from '../../lists.ts'
import { adaptiveLevel, campaignId, type Brief } from '../../protocol.ts'
import type { Chapter } from '../../story/index.ts'
import { InspectDeck, Level, filterDecks, skillName, type Library } from '../deckPicker.tsx'
import { ChangeDeck } from '../playDecks.tsx'
import { identityName } from '../cards/names.ts'
import type { StartSolo } from '../navigation.ts'
import { Icon } from '../icons.tsx'
import { useStored } from '../storage.ts'
import { Voice } from './dialogue.tsx'
import { MissionStory, Orders, milestone, protagonist } from './mission.tsx'
import { finishChapter, type Save } from './save.ts'
import { Replays } from './speech.tsx'
import { LessonText } from '../table/LessonText.tsx'

type BriefingProps = {
  chapter: Chapter
  save: Save
  attempt?: Brief
  all: Library
  solo: StartSolo
  go: (s: 'deck') => void
  watch: (id: string) => void
  update: (save: Save) => void
  voiceLevel: number
  lesson?: { play: () => void; resume: boolean }
}

export function Briefing(props: BriefingProps) {
  const { t } = useLanguage()
  const { chapter, save, attempt, watch, update, voiceLevel } = props
  const result = attempt?.winner
  return (
    <article className="narrow panel briefing">
      {result !== chapter.side && (
        <>
          <MissionStory chapter={chapter} />
          <Orders chapter={attempt && !result ? { ...chapter, fullGame: attempt.fullGame } : chapter} points={7} />
        </>
      )}
      {attempt && (!result || result === chapter.side) ? (
        <>
          {result && (
            <div className="resolution" data-voice={chapter.winLine.speaker}>
              <h3>{t(catalogKey(milestone(chapter.mission, winCondition(attempt))))}</h3>
              <Replays key={attempt.id} level={voiceLevel}>
                <Voice line={chapter.winLine} />
              </Replays>
            </div>
          )}
          <div className="row briefingActions">
            <button
              className="primary"
              onClick={() => (result ? update(finishChapter(save, winCondition(attempt))) : watch(attempt.id))}
            >
              {t(result ? 'Continue story' : 'Resume match')} <Icon name="arrow" />
            </button>
          </div>
        </>
      ) : (
        <Loadout {...props} />
      )}
    </article>
  )
}

function Loadout({ chapter, save, attempt, all, solo, go, lesson }: BriefingProps) {
  const { card, t } = useLanguage()
  const { number, flags } = save
  const result = attempt?.winner
  const [options, prefs] = useStored('chapter-loadout', { key: '', level: -1, deck: '' })
  // Keep the original loadout key across script revisions.
  const run = campaignId + '.1-' + save.id + '-'
  const group = run + number
  const adaptive = options.level === adaptiveLevel && options.key?.startsWith(run)
  const { deck, level } = options.key === group ? options : { deck: '', level: adaptive ? adaptiveLevel : -1 }
  const setLevel = (level: number) => prefs({ key: group, level, deck })
  const pick = (deck: string) => prefs({ key: group, level, deck })
  const fixed = fixedList(decks[chapter.deck].format)
  const stale = all[deck] && validate(all[deck]).length > 0
  const key = !fixed && all[deck]?.side === chapter.side && !stale ? deck : chapter.deck
  const skill = level < 0 ? chapter.level : level
  const plan = key === chapter.deck ? chapter.strategy : all[key].plan
  return (
    <>
      {result && <p><LessonText>{chapter.debrief}</LessonText></p>}
      {stale && <p>{t('{name} needs edits in the Deck workshop. The chapter deck is selected.', { name: opaque(all[deck].name) })}</p>}
      {!chapter.fullGame && key !== chapter.deck && (
        <p className="substitution">
          {t('This chapter is set up for {name}. Your deck only gets preset cards it contains. Some objectives may be harder or impossible with a different deck.', { name: t(catalogKey(decks[chapter.deck].name)) })}
        </p>
      )}
      <details className="loadout" open={!!result}>
        <summary>
          {t('Deck, strategy & difficulty')}
          <span>{decks[key] ? t(catalogKey(all[key].name)) : all[key].name} · {t(skillName(skill))}</span>
          {number === 1 && <span>
            {t('{player} is Iara’s identity card. {enemy} is {opponent}’s.', {
              player: identityName(card(cards[all[key].identity]).title),
              enemy: identityName(card(cards[decks[chapter.enemyDeck].identity]).title),
              opponent: t(catalogKey(chapter.opponent)),
            })}
          </span>}
        </summary>
        {plan && <p><LessonText>{plan}</LessonText></p>}
        <div className="duel">
          <div>
            {!fixed && <ChangeDeck side={chapter.side} selected={key} choose={pick}
              lists={filterDecks(all, chapter.side, d => !fixedList(d.format))} />}
            <InspectDeck id={key} deck={all[key]} />
          </div>
          <div>
            <Level value={skill} change={setLevel} />
            <details className="enemy-plan">
              <summary>{t('Opponent strategy')}</summary>
              <small>{t(catalogKey(decks[chapter.enemyDeck].name))}</small>
              <p><LessonText>{decks[chapter.enemyDeck].plan ?? ''}</LessonText></p>
            </details>
          </div>
        </div>
      </details>
      <div className="row briefingActions">
        <button
          className="primary"
          onClick={() =>
            solo({
              chapter: number,
              flags,
              runId: save.id,
              deck: all[key],
              level: skill,
              side: chapter.side,
            })
          }
        >
          {result ? t('Retry match') : t('Play as {name}', { name: display(protagonist(chapter, t)) })}
          <Icon name="arrow" />
        </button>
        {lesson && (
          <button className="lessonOffer" title={t('Learn to play · Your briefing is saved')} onClick={lesson.play}>
            <small>{t(chapter.side === 'runner' ? 'New to Runner?' : 'New to Corp?')}</small>
            {t(lesson.resume ? 'Resume lesson' : 'Try a lesson')}
          </button>
        )}
        {!fixed && <button onClick={() => go('deck')}>{t('Tune deck')}</button>}
      </div>
    </>
  )
}
