import { catalogKey } from '../i18n/messages.ts'
import { display } from '../i18n/slots.ts'
import { useLanguage } from '../i18n/language.tsx'
import { winCondition } from '../../outcomes.ts'
import { useEffect, useMemo, useState } from 'react'
import { getChapter, chapterCount, storyVersion } from '../../story/index.ts'
import { library as decks } from '../../lists.ts'
import { campaignId, type Brief } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { Glyph } from '../icons.tsx'
import { two, Modal } from '../shared.tsx'
import { DeckList, type Library } from '../deckPicker.tsx'
import type { Navigation, StartSolo } from '../navigation.ts'
import { introduction, pendingLesson } from '../../story/course.ts'
import { Briefing } from './briefing.tsx'
import { sceneAt, SceneReader } from './dialogue.tsx'
import { Journal } from './journal.tsx'
import { pointOfView } from './mission.tsx'
import { fresh, isCurrentChapter, type Save } from './save.ts'
import { keywordText } from '../table/keywordText.tsx'
import { Scene } from './scene.tsx'

function useChapterAttempt(save: Save, games: Brief[], online: boolean) {
  const { id: runId, number: chapter, phase } = save
  const current = phase === 'brief' ? games.find(g => isCurrentChapter(save, g)) : undefined
  // The lobby includes every open match and the latest campaign result per
  // chapter. A different story run may have displaced this run's result.
  const latest = phase === 'brief' && games.find(g =>
    g.campaign === campaignId && g.chapter === chapter && g.winner &&
    g.runId && g.runId !== 'lessons' && g.runId !== 'practice')
  const lookup = !!latest && latest.runId !== runId && (!current || latest.at >= current.at)
  const [result, found] = useState<{ runId: string; chapter: number; attempt?: Brief; error?: string }>()
  const match = lookup && result?.runId === runId && result.chapter === chapter ? result : undefined
  useEffect(() => {
    if (!lookup || !online) return found(undefined)
    if (match) return
    let active = true
    rpc<Brief | null>('chapterAttempt', { runId, chapter }).then(
      attempt => { if (active) found({ runId, chapter, attempt: attempt ?? undefined }) },
      error => { if (active) found({ runId, chapter, error: error.message }) },
    )
    return () => { active = false }
  }, [lookup, online, runId, chapter, match])
  return {
    attempt: match?.attempt && current?.id !== match.attempt.id ? match.attempt : current,
    checking: lookup && !match,
    error: match?.error,
    retry: () => found(undefined),
  }
}

export function Campaign({
  save,
  update,
  all,
  games,
  online,
  solo,
  startLesson,
  watch,
  go,
  voiceLevel,
}: {
  save: Save
  update: (s: Save) => void
  all: Library
  games: Brief[]
  online: boolean
  solo: StartSolo
  startLesson: Navigation['startLesson']
  watch: (m: string) => void
  go: (s: 'deck') => void
  voiceLevel: number
}) {
  const { t } = useLanguage()
  const { number, flags, phase } = save
  const [journal, read] = useState(0)
  const [review, setReview] = useState('')
  const [restart, setRestart] = useState(false)
  const { attempt, checking, error, retry } = useChapterAttempt(save, games, online)
  const reason = phase === 'brief' ? winCondition(attempt) : winCondition(save.outcomes?.[number])
  const chapter = useMemo(() => getChapter(number, flags, reason), [number, flags, reason])
  const { choice, side } = chapter
  const intro = introduction(side)
  const offerLesson = number === (intro.chapter ?? 1) && !games.some(g => g.side === side && g.winner === side)
  const scene = sceneAt(chapter, save)
  const write = (change: Partial<Save>) => update({ ...save, edition: storyVersion, line: 0, ...change })

  function leaveScene() {
    if (phase === 'opening') return write({ phase: 'brief' })
    if (phase === 'closing' && choice) return write({ phase: 'choice' })
    write(number === chapterCount ? { phase: 'end' } : { phase: 'opening', number: number + 1 })
  }

  return (
    <section className={'story ' + chapter.side}>
      <Scene shot={scene.art} speaker={scene.reading || phase === 'response' ? scene.cue.speaker : ''} />
      <header>
        <small>
          {t(catalogKey(scene.time))} · <span>{t(catalogKey(scene.location))}</span>
        </small>
        <h2>
          <span className="chapterNumber">{two(number)}</span> {t(catalogKey(chapter.title))}
        </h2>
        <div className="chapter-nav">
          {scene.reading && <span>{t('Playing {name}', { name: display(pointOfView(chapter, t)) })}</span>}
          <button aria-haspopup="dialog" onClick={() => read(number)}>
            {t('Recap & journal')}
          </button>
        </div>
      </header>
      {phase === 'end' ? (
        <article className="narrow panel">
          <small>{t('End of campaign')}</small>
          <h1>{t('Second Shift')}</h1>
          <p>{t('São Paulo ·')} {t(flags.tape === 'commission' ? 'New shift commissioned' : 'Production ended')}</p>
          <p>{t('Card designs by Null Signal Games. Original story and game for this edition.')}</p>
          <button className="primary" onClick={() => read(chapterCount)}>
            {t('Revisit the story')}
          </button>
          <button onClick={() => setRestart(true)}>{t('Start a new story')}</button>
        </article>
      ) : checking || error ? (
        <article className="narrow panel briefing" role="status">
          {error ? <><p>{t(catalogKey(error))}</p><button onClick={retry}>{t('Retry')}</button></>
            : <p>{t(online ? 'Checking chapter progress…' : 'Reconnecting…')}</p>}
        </article>
      ) : phase === 'brief' ? (
        <Briefing {...{ chapter, save, attempt, all, solo, go, watch, update, voiceLevel }}
          lesson={offerLesson ? {
            play: () => startLesson(intro),
            resume: !!pendingLesson(games, intro.key),
          } : undefined}
        />
      ) : phase === 'choice' && choice ? (
        <article className="narrow panel">
          <h2>{t(catalogKey(choice.prompt))}</h2>
          {choice.options.map((o) => (
            <div className="choice" key={o.value} data-voice={o.portrait}>
              <button
                onClick={() => write({ phase: 'response', flags: { ...flags, [choice.key]: o.value } })}
              >
                {o.portrait && <i className="portrait" aria-hidden="true" />}
                <strong>{t(catalogKey(o.label))}</strong>
                <span>{o.deck ? keywordText(o.note, undefined, true) : t(catalogKey(o.note))}</span>
              </button>
              {o.deck && (
                <button className="bare" onClick={() => setReview(o.deck!)}>
                  {t('Preview {name}', { name: t(catalogKey(decks[o.deck].name)) })} <Glyph name="launch" />
                </button>
              )}
            </div>
          ))}
        </article>
      ) : (
        <SceneReader
          {...{ chapter, save, scene, voiceLevel }}
          turnPage={line => write({ line })}
          leave={leaveScene}
        />
      )}
      {!!journal && (
        <Journal
          {...{ save, journal, read, voiceLevel, solo }}
          line={scene.line}
          restart={() => setRestart(true)}
        />
      )}
      {review && (
        <Modal close={() => setReview('')}>
          <DeckList deck={decks[review]} />
        </Modal>
      )}
      {restart && (
        <Modal close={() => setRestart(false)}>
          <h2>{t('Start again?')}</h2>
          <p>
            {t('This resets the chapter journal and story choices. Your match history and decks remain available.')}
          </p>
          <button
            onClick={() => {
              update(fresh())
              setRestart(false)
              read(0)
            }}
          >
            {t('Restart')}
          </button>
        </Modal>
      )}
    </section>
  )
}
