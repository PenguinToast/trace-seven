import { fixedList, validate } from '../../catalog.ts'
import { library as decks } from '../../lists.ts'
import { campaignId, type Brief } from '../../protocol.ts'
import { training, type Chapter } from '../../story/index.ts'
import { Selector, Level, filterDecks, type Library } from '../deckPicker.tsx'
import type { StartSolo } from '../navigation.ts'
import { Icon } from '../shared.tsx'
import { useStored } from '../storage.ts'
import { Voice } from './dialogue.tsx'
import { MissionStory, Orders, milestone } from './mission.tsx'
import { finishChapter, type Save } from './save.ts'
import { Replays } from './speech.tsx'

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
}

export function Briefing(props: BriefingProps) {
  const { chapter, save, attempt, watch, update, voiceLevel } = props
  const result = attempt?.winner
  return (
    <article className="narrow panel briefing">
      <MissionStory chapter={chapter} />
      {result !== chapter.side && (
        <Orders chapter={attempt && !result ? { ...chapter, fullGame: attempt.fullGame } : chapter} points={7} />
      )}
      {attempt && (!result || result === chapter.side) ? (
        <>
          {result && (
            <div className="resolution" data-voice={chapter.winLine.speaker}>
              <h3>{milestone(chapter.mission, attempt.reason)}</h3>
              <Replays key={attempt.id} level={voiceLevel}>
                <Voice line={chapter.winLine} />
              </Replays>
            </div>
          )}
          <div className="row briefingActions">
            <button
              className="primary"
              onClick={() => (result ? update(finishChapter(save, attempt.reason)) : watch(attempt.id))}
            >
              {result ? 'Continue story' : 'Resume match'} <Icon name="arrow" />
            </button>
          </div>
        </>
      ) : (
        <Loadout {...props} />
      )}
    </article>
  )
}

function Loadout({ chapter, save, attempt, all, solo, go }: BriefingProps) {
  const { number, flags } = save
  const result = attempt?.winner
  const [guided, setGuided] = useStored('scripted-lessons', true)
  const lesson = training[number]
  const teaching = !!lesson && guided
  const [options, prefs] = useStored('chapter-loadout', { key: '', level: -1, deck: '' })
  // Keep the original loadout key across script revisions.
  const group = campaignId + '.1-' + save.id + '-' + number
  const { deck, level } = options.key === group ? options : { deck: '', level: -1 }
  const setLevel = (level: number) => prefs({ key: group, level, deck })
  const pick = (deck: string) => prefs({ key: group, level, deck })
  const fixed = fixedList(decks[chapter.deck].format)
  const stale = all[deck] && validate(all[deck]).length > 0
  const key = !fixed && all[deck]?.side === chapter.side && !stale ? deck : chapter.deck
  const skill = level < 0 ? chapter.level : level
  return (
    <>
      {lesson && (
        <label className="guidedChoice">
          <input type="checkbox" checked={guided} onChange={() => setGuided(!guided)} />
          <span>
            Guide me step by step
            <small>
              Scripted {lesson === 'runnerTerms' ? 'opening' : 'lesson'} · switch to free play anytime
            </small>
          </span>
        </label>
      )}
      {result && <p>{chapter.debrief}</p>}
      {stale && <p>{all[deck].name} needs edits in the Deck workshop. The chapter deck is selected.</p>}
      {!chapter.fullGame && key !== chapter.deck && (
        <p className="substitution">
          This chapter is set up for {decks[chapter.deck].name}. Your deck only gets preset cards it
          contains. Some objectives may be harder or impossible with a different deck.
        </p>
      )}
      <details
        className="loadout"
        key={String(teaching)}
        open={!!result || (!teaching && matchMedia('(min-width: 681px)').matches)}
      >
        <summary>{teaching ? 'Lesson deck and free play difficulty' : 'Deck, strategy and difficulty'}</summary>
        {!result && !teaching && <p>{key === chapter.deck ? chapter.lesson : all[key].plan}</p>}
        <div className="duel">
          <div>
            <Selector
              showIdentity={false}
              lists={filterDecks(all, chapter.side, (d) =>
                fixed ? d === decks[chapter.deck] : !fixedList(d.format),
              )}
              deck={key}
              select={pick}
            />
          </div>
          <div>
            <Level
              value={skill}
              change={setLevel}
              caption={teaching ? 'Free play difficulty' : 'Opponent skill'}
            />
            <details className="enemy-plan">
              <summary>Opponent strategy</summary>
              <small>{decks[chapter.enemyDeck].name}</small>
              <p>{decks[chapter.enemyDeck].plan}</p>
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
              guided: teaching,
              flags,
              runId: save.id,
              deck: all[key],
              level: skill,
              side: chapter.side,
            })
          }
        >
          {result ? 'Retry match' : 'Play as ' + chapter.side}
          <Icon name="arrow" />
        </button>
        {!fixed && <button onClick={() => go('deck')}>Tune deck</button>}
      </div>
    </>
  )
}
