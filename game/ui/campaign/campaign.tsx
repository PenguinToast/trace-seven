import { useLayoutEffect, useRef, useState } from 'react'
import {
  getChapter,
  chapterCount,
  storyVersion,
  cast,
  type Chapter,
  type Line,
  type Flags,
} from '../../story/index.ts'
import { fixedList, validate } from '../../catalog.ts'
import { library as decks } from '../../lists.ts'
import { MissionStory, Orders, milestone, pointOfView } from './mission.tsx'
import { Scene } from './scene.tsx'
import { Listen, Replays, Speech } from './speech.tsx'
import { uid, useStored } from '../client.ts'
import { campaignId, type Brief } from '../../protocol.ts'
import { Icon, two, Modal } from '../shared.tsx'
import { Selector, Level, filterDecks, DeckList, type Library } from '../decks.tsx'
export type Save = {
  number: number
  flags: Flags
  outcomes?: Partial<Record<number, string>>
  line: number
  phase: 'opening' | 'brief' | 'closing' | 'choice' | 'response' | 'end'
  id: string
  edition?: string
}
// Practice wins and later retries must not rewrite the journal for this run.
export function finishChapter(save: Save, reason?: string): Save {
  return {
    ...save,
    edition: storyVersion,
    phase: 'closing',
    line: 0,
    outcomes: { ...save.outcomes, [save.number]: reason },
  }
}
export const fresh = (): Save => ({
  edition: storyVersion,
  number: 1,
  flags: {},
  line: 0,
  phase: 'opening',
  id: campaignId + '-' + uid().slice(0, 32),
})
const speakerName = (line: Line) =>
  line.anonymous ? 'Voice on the line' : line.speaker ? cast[line.speaker].name : 'Narration'
const channel = (line: Line) => (line.recording ? 'Playback' : line.wire ? 'On comms' : '')
const byline = (line: Line) => [speakerName(line), channel(line)].filter(Boolean).join(' · ')

function Readout({ label, text }: NonNullable<Line['readout']>) {
  return (
    <div className="readout">
      <strong>{label}</strong>
      {text}
    </div>
  )
}

export function Voice({
  line,
  level,
  index,
  next,
}: {
  line: Line
  level?: number
  index?: number
  next?: () => void
}) {
  const speaker = line.speaker && cast[line.speaker]
  const text = useRef<HTMLDivElement>(null)
  // Long lines can scroll separately from the controls on a small screen.
  useLayoutEffect(() => {
    if (index === undefined) return
    const el = text.current!
    el.scrollTop = 0
    const check = () => el.toggleAttribute('data-more', el.scrollHeight - el.clientHeight - el.scrollTop > 2)
    const resize = new ResizeObserver(check)
    resize.observe(el)
    resize.observe(el.querySelector('p')!)
    el.addEventListener('scroll', check)
    return () => {
      resize.disconnect()
      el.removeEventListener('scroll', check)
    }
  }, [index])
  return (
    <>
      <div className="byline">
        {speaker ? (
          <>
            <i className="portrait" aria-hidden="true" />
            <div>
              <b>{speakerName(line)}</b>
              {!line.anonymous && <span>{speaker.role}</span>}
              {(line.recording || line.wire) && (
                <span className="wire">
                  <i aria-hidden="true" />
                  {channel(line)}
                </span>
              )}
            </div>
          </>
        ) : (
          <div className="narrator">Narration</div>
        )}
        {level !== undefined ? (
          <Speech line={line} level={level} index={index} next={next} />
        ) : (
          <Listen line={line} name={byline(line)} />
        )}
      </div>
      <div className="spokenLine">
        <div ref={text} aria-live={level === undefined ? undefined : 'polite'} aria-atomic="true">
          {level !== undefined && <span className="spokenName">{byline(line)}</span>}
          <p key={index}>{line.text}</p>
          {line.readout && <Readout {...line.readout} />}
        </div>
        {index !== undefined && (
          <button
            className="readMore"
            aria-label="Show more of this line"
            onClick={() => {
              const el = text.current!
              const next = el.scrollTop + Math.max(24, el.clientHeight - 42)
              el.scrollTop = next + el.clientHeight >= el.scrollHeight - 12 ? el.scrollHeight : next
            }}
          >
            ↓
          </button>
        )}
      </div>
    </>
  )
}

// Keep the setup or last speaker in view without making a reader advance twice.
function Context({ chapter, save, line }: { chapter: Chapter; save: Save; line: number }) {
  const { phase, number } = save
  if (phase === 'opening' && !line)
    return number > 1 ? (
      <aside className="scene-context">
        <b>Story so far</b> {chapter.recap}
      </aside>
    ) : null
  if (phase !== 'opening' && phase !== 'closing') return null
  // Never carry a conversation into a new time or place.
  if (line && (chapter[phase][line].time || chapter[phase][line].location)) return null
  const last = line ? chapter[phase][line - 1] : chapter.winLine
  return (
    <aside
      className="scene-context"
      aria-label={line ? 'Previous line' : 'After the match'}
      data-voice={last.speaker}
    >
      <b>{byline(last)}</b> {last.text}
      {last.readout && <Readout {...last.readout} />}
    </aside>
  )
}

// A journal entry shows Luz as she was when it happened, even on a completed save.
function hasBody(chapter: number, afterMatch: boolean) {
  return chapter > 8 || (chapter === 8 && afterMatch)
}

function Passage({ label, lines, body }: { label: string; lines: Line[]; body: boolean }) {
  if (!lines.length) return null
  return (
    <section className="passage" data-body={body}>
      <h3>{label}</h3>
      {lines.map((l, i) => (
        <div key={i} data-voice={l.speaker}>
          {(l.time || l.location) && <h4>{[l.time, l.location].filter(Boolean).join(' · ')}</h4>}
          <Voice line={l} />
        </div>
      ))}
    </section>
  )
}

export function Campaign({
  save,
  update,
  all,
  games,
  solo,
  watch,
  go,
  voiceLevel,
}: {
  save: Save
  update: (s: Save) => void
  all: Library
  games: Brief[]
  solo: (p: any) => void
  watch: (m: string) => void
  go: (s: string) => void
  voiceLevel: number
}) {
  const { number, flags, phase } = save
  const [guided, setGuided] = useStored('scripted-lessons', true)
  const canTeach = [1, 2, 4].includes(number)
  const teaching = canTeach && guided
  const [journal, read] = useState(0),
    [review, setReview] = useState(''),
    [restart, setRestart] = useState(false)
  const [options, prefs] = useStored('chapter-loadout', { key: '', level: -1, deck: '' })
  // Keep the original loadout key across script revisions.
  const group = campaignId + '.1-' + save.id + '-' + number
  const { deck, level } = options.key === group ? options : { deck: '', level: -1 }
  const setLevel = (level: number) => prefs({ key: group, level, deck })
  const pick = (deck: string) => prefs({ key: group, level, deck })
  const attempt = games.find((g) => g.campaign === campaignId && g.runId === save.id && g.chapter === number)
  const c = getChapter(number, flags, phase === 'brief' ? attempt?.reason : save.outcomes?.[number])
  const write = (change: Partial<Save>) => update({ ...save, edition: storyVersion, line: 0, ...change })
  const next = () => {
    setLevel(-1)
    pick('')
    write(number === chapterCount ? { phase: 'end' } : { phase: 'opening', number: number + 1 })
  }
  const result = attempt?.winner
  const closeScene = () =>
    phase === 'opening' ? write({ phase: 'brief' }) : c.choice ? write({ phase: 'choice' }) : next()
  const scene = phase === 'opening' || phase === 'closing'
  const lines = ['opening', 'brief'].includes(phase) ? c.opening : c.closing
  const body = hasBody(number, lines === c.closing)
  // Line numbers from an earlier edition can point into the middle of a different conversation.
  const line = !scene ? lines.length - 1 : save.edition === storyVersion && lines[save.line] ? save.line : 0
  const selected = c.choice?.options.find((o) => flags[c.choice!.key] === o.value)
  const bit = phase === 'response' && selected ? selected.response : lines[line]
  let artKey = lines[0].art ?? 'radio'
  let { time, location } = c
  for (const cue of lines.slice(0, line + 1)) {
    artKey = cue.art ?? artKey
    time = cue.time ?? time
    location = cue.location ?? location
  }
  const stale = all[deck] && validate(all[deck]).length > 0
  const key = !fixedList(decks[c.deck].format) && all[deck]?.side === c.side && !stale ? deck : c.deck
  const jc = getChapter(journal || 1, flags, save.outcomes?.[journal])
  const response = jc.choice?.options.find((o) => flags[jc.choice!.key] === o.value)
  const past = journal < number || phase === 'end'
  const after = past || !['opening', 'brief'].includes(phase)
  const beforeMatch = !past && phase === 'opening' ? jc.opening.slice(0, line + 1) : jc.opening
  const afterMatch = !after ? [] : !past && phase === 'closing' ? jc.closing.slice(0, line + 1) : jc.closing
  // The cast on each journal page reflects what the reader knew then.
  const introduced = (key: string) =>
    key === 'Iara' ||
    key === 'Beto' ||
    (key === 'Luz' && journal > 2) ||
    (key === 'Celia' && journal > 3) ||
    [...beforeMatch, ...afterMatch].some((l) => l.speaker === key && !l.anonymous)
  return (
    <section className={'story ' + c.side}>
      <Scene shot={bit.art ?? artKey} speaker={scene || phase === 'response' ? bit.speaker : ''} />
      <header>
        <small>
          {time} · {location}
        </small>
        <h2>
          {two(number)}　{c.title}
        </h2>
        <div className="chapter-nav">
          {phase !== 'brief' && <span>Playing {pointOfView(c)}</span>}
          <button aria-haspopup="dialog" onClick={() => read(number)}>
            Recap &amp; journal
          </button>
        </div>
      </header>
      {phase === 'end' ? (
        <article className="narrow panel">
          <small>End of campaign</small>
          <h1>Second Shift</h1>
          <p>São Paulo · {flags.tape === 'commission' ? 'New shift commissioned' : 'Production ended'}</p>
          <p>Card designs by Null Signal Games. Original story and game for this edition.</p>
          <button className="primary" onClick={() => read(chapterCount)}>
            Revisit the story
          </button>
          <button onClick={() => setRestart(true)}>Start a new story</button>
        </article>
      ) : phase === 'brief' ? (
        <article className="narrow panel briefing">
          <MissionStory chapter={c} />
          {result !== c.side && (
            <Orders chapter={attempt && !result ? { ...c, fullGame: attempt.fullGame } : c} points={7} />
          )}
          {attempt && (!result || result === c.side) ? (
            <>
              {result && (
                <div className="resolution" data-voice={c.winLine.speaker}>
                  <h3>{milestone(c.mission, attempt.reason)}</h3>
                  <Replays key={attempt.id} level={voiceLevel}>
                    <Voice line={c.winLine} />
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
            <>
              {canTeach && (
                <label className="guidedChoice">
                  <input type="checkbox" checked={guided} onChange={() => setGuided(!guided)} />
                  <span>
                    Guide me step by step
                    <small>
                      Scripted {number === 2 ? 'opening' : 'lesson'} · switch to free play anytime
                    </small>
                  </span>
                </label>
              )}
              {result && <p>{c.debrief}</p>}
              {stale && <p>{all[deck].name} needs edits in the Deck workshop. The chapter deck is selected.</p>}
              {!c.fullGame && key !== c.deck && (
                <p className="substitution">
                  This chapter is set up for {decks[c.deck].name}. Your deck only gets preset cards it
                  contains. Some objectives may be harder or impossible with a different deck.
                </p>
              )}
              <details
                className="loadout"
                key={String(teaching)}
                open={!!result || (!teaching && matchMedia('(min-width: 681px)').matches)}
              >
                <summary>{teaching ? 'Lesson deck and free play difficulty' : 'Deck, strategy and difficulty'}</summary>
                {!result && !teaching && <p>{key === c.deck ? c.lesson : all[key].plan}</p>}
                <div className="duel">
                  <div>
                    <Selector
                      showIdentity={false}
                      lists={filterDecks(all, c.side, (d) =>
                        fixedList(decks[c.deck].format) ? d === decks[c.deck] : !fixedList(d.format),
                      )}
                      deck={key}
                      select={pick}
                    />
                  </div>
                  <div>
                    <Level
                      value={level < 0 ? c.level : level}
                      change={setLevel}
                      caption={canTeach && guided ? 'Free play difficulty' : 'Opponent skill'}
                    />
                    <details className="enemy-plan">
                      <summary>Opponent strategy</summary>
                      <small>{decks[c.enemyDeck].name}</small>
                      <p>{decks[c.enemyDeck].plan}</p>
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
                      guided: canTeach && guided,
                      flags,
                      runId: save.id,
                      deck: all[key],
                      level: level < 0 ? c.level : level,
                      side: c.side,
                    })
                  }
                >
                  {result ? 'Retry match' : 'Play as ' + c.side}
                  <Icon name="arrow" />
                </button>
                {!fixedList(decks[c.deck].format) && <button onClick={() => go('deck')}>Tune deck</button>}
              </div>
            </>
          )}
        </article>
      ) : phase === 'choice' && c.choice ? (
        <article className="narrow panel">
          <h2>{c.choice.prompt}</h2>
          {c.choice.options.map((o) => (
            <div className="choice" key={o.value} data-voice={o.portrait}>
              <button
                onClick={() => write({ phase: 'response', flags: { ...flags, [c.choice!.key]: o.value } })}
              >
                {o.portrait && <i className="portrait" aria-hidden="true" />}
                <strong>{o.label}</strong>
                <span>{o.note}</span>
              </button>
              {o.deck && (
                <button className="bare" onClick={() => setReview(o.deck!)}>
                  Preview {decks[o.deck].name} ↗
                </button>
              )}
            </div>
          ))}
        </article>
      ) : (
        <div className="scene-reader">
          <Context key={line} chapter={c} save={save} line={line} />
          {phase === 'response' && selected && (
            <aside className="scene-context">
              <b>Your choice</b> {selected.label}
            </aside>
          )}
          <article className="dialogue" data-voice={bit.speaker} data-body={body}>
            <Voice
              key={save.id + number + phase}
              line={bit}
              level={voiceLevel}
              index={line}
              next={scene && line < lines.length - 1 ? () => write({ line: line + 1 }) : undefined}
            />
            <div className="row">
              {scene && (
                <>
                  <button className="bare" onClick={closeScene}>
                    Skip scene
                  </button>
                  <button
                    className="bare"
                    aria-label="Previous line"
                    disabled={!line}
                    onClick={() => write({ line: line - 1 })}
                  >
                    ‹
                  </button>
                  <small>
                    {two(line + 1)} / {two(lines.length)}
                  </small>
                </>
              )}
              <button
                autoFocus
                className="primary"
                onClick={() =>
                  !scene ? next() : line === lines.length - 1 ? closeScene() : write({ line: line + 1 })
                }
              >
                Continue <Icon name="arrow" />
              </button>
            </div>
          </article>
        </div>
      )}
      {!!journal && (
        <Modal close={() => read(0)}>
          <small>Chapter journal</small>
          <div className="journal-pages">
            {Array.from({ length: chapterCount }, (_, i) => (
              <button
                key={i}
                disabled={i >= number}
                className={journal === i + 1 ? 'primary' : ''}
                aria-current={journal === i + 1 || undefined}
                aria-label={'Chapter ' + (i + 1)}
                onClick={(e) => {
                  e.currentTarget.closest('dialog')?.scrollTo(0, 0)
                  read(i + 1)
                }}
              >
                {two(i + 1)}
              </button>
            ))}
          </div>
          <h2>{jc.title}</h2>
          <small>
            {jc.time} · {jc.location}
          </small>
          <div className="journal-recap">
            <h3>{journal === 1 ? 'Where it starts' : 'Story so far'}</h3>
            <p>{jc.recap}</p>
          </div>
          <details className="journal-cast" data-body={hasBody(journal, after)}>
            <summary>Who’s who</summary>
            {Object.entries(cast)
              .filter(([key]) => introduced(key))
              .map(([key, person]) => (
                <div key={key} data-voice={key}>
                  <i className="portrait" aria-hidden="true" />
                  <div>
                    <h3>{person.name}</h3>
                    <p>{person.bio}</p>
                  </div>
                </div>
              ))}
          </details>
          {(journal < number || phase === 'end') && (
            <button
              onClick={() =>
                solo({ chapter: journal, side: jc.side, flags, level: jc.level, runId: 'practice' })
              }
            >
              Replay mission in practice
            </button>
          )}
          <Replays key={journal} level={voiceLevel}>
            <Passage label="Before the match" body={hasBody(journal, false)} lines={beforeMatch} />
            {(after || phase === 'brief') && (
              <div className={'journal-match ' + jc.side}>
                <MissionStory chapter={jc} journal />
                {after && (
                  <div className="resolution" data-voice={jc.winLine.speaker}>
                    <h3>{milestone(jc.mission, save.outcomes?.[journal])}</h3>
                    <Voice line={jc.winLine} />
                  </div>
                )}
              </div>
            )}
            <Passage label="After the match" body={hasBody(journal, true)} lines={afterMatch} />
            {response && (
              <Passage
                label={'Your choice · ' + response.label}
                body={hasBody(journal, true)}
                lines={[response.response]}
              />
            )}
          </Replays>
          <div className="row wrap">
            <button className="bare" onClick={() => setRestart(true)}>
              Restart campaign
            </button>
            {journal < number && (
              <button
                onClick={(e) => {
                  e.currentTarget.closest('dialog')?.scrollTo(0, 0)
                  read(journal + 1)
                }}
              >
                Next chapter <Icon name="arrow" />
              </button>
            )}
          </div>
        </Modal>
      )}
      {review && (
        <Modal close={() => setReview('')}>
          <DeckList deck={decks[review]} />
        </Modal>
      )}
      {restart && (
        <Modal close={() => setRestart(false)}>
          <h2>Start again?</h2>
          <p>
            This resets the chapter journal and story choices. Your match history and decks remain available.
          </p>
          <button
            onClick={() => {
              update(fresh())
              setRestart(false)
              read(0)
              pick('')
              setLevel(-1)
            }}
          >
            Restart
          </button>
        </Modal>
      )}
    </section>
  )
}
