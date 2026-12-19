import { visibleLimit } from '../disabled.ts'
import { catalogKey, type Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef } from 'react'
import { cast, chapterCount, storyVersion, type Chapter, type Line } from '../../story/index.ts'
import { Glyph, Icon } from '../icons.tsx'
import { two } from '../shared.tsx'
import { Listen, Speech } from './speech.tsx'
import type { Save } from './save.ts'

const speakerName = (line: Line) =>
  line.anonymous ? 'Voice on the line' : line.speaker ? cast[line.speaker].name : 'Narration'
const channel = (line: Line) => (line.recording ? 'Playback' : line.wire ? 'On comms' : '')
const byline = (line: Line, t: Translate) =>
  [t(speakerName(line)), channel(line) && t(channel(line))].filter(Boolean).join(' · ')

function Readout({ label, text }: NonNullable<Line['readout']>) {
  const { t } = useLanguage()
  return (
    <div className="readout">
      <strong>{t(catalogKey(label))}</strong>
      {t(catalogKey(text))}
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
  const { t, phrase } = useLanguage()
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
              <b>{t(speakerName(line))}</b>
              {!line.anonymous && <span>{t(speaker.role)}</span>}
              {(line.recording || line.wire) && (
                <span className="wire">
                  <i aria-hidden="true" />
                  {t(channel(line))}
                </span>
              )}
            </div>
          </>
        ) : (
          <div className="narrator">{t('Narration')}</div>
        )}
        {level !== undefined ? (
          <Speech line={line} level={level} index={index} next={next} />
        ) : (
          <Listen line={line} name={byline(line, t)} />
        )}
      </div>
      <div className="spokenLine">
        <div ref={text} aria-live={level === undefined ? undefined : 'polite'} aria-atomic="true">
          {level !== undefined && <span className="spokenName">{byline(line, t)}</span>}
          <p key={index}>{phrase(line.text, line.meaning)}</p>
          {line.readout && <Readout {...line.readout} />}
        </div>
        {index !== undefined && (
          <button
            className="readMore"
            aria-label={t('Show more of this line')}
            onClick={() => {
              const el = text.current!
              const next = el.scrollTop + Math.max(24, el.clientHeight - 42)
              el.scrollTop = next + el.clientHeight >= el.scrollHeight - 12 ? el.scrollHeight : next
            }}
          >
            <Glyph name="down" />
          </button>
        )}
      </div>
    </>
  )
}

// Keep the setup or last speaker in view without making a reader advance twice.
function Context({ chapter, save, line }: { chapter: Chapter; save: Save; line: number }) {
  const { t, phrase } = useLanguage()
  const { phase, number } = save
  if (phase === 'opening' && !line)
    return number > 1 ? (
      <aside className="scene-context">
        <b>{t('Story so far')}</b> {t(catalogKey(chapter.recap))}
      </aside>
    ) : null
  if (phase !== 'opening' && phase !== 'closing') return null
  // Never carry a conversation into a new time or place.
  if (line && (chapter[phase][line].time || chapter[phase][line].location)) return null
  const last = line ? chapter[phase][line - 1] : chapter.winLine
  return (
    <aside
      className="scene-context"
      aria-label={t(line ? 'Previous line' : 'After the match')}
      data-voice={last.speaker}
    >
      <b>{byline(last, t)}</b> {phrase(last.text, last.meaning)}
      {last.readout && <Readout {...last.readout} />}
    </aside>
  )
}

// A journal entry shows Luz as she was when it happened, even on a completed save.
export function hasBody(chapter: number, afterMatch: boolean) {
  return chapter > 8 || (chapter === 8 && afterMatch)
}

// The briefing and response keep the preceding scene's last shot.
export function sceneAt(chapter: Chapter, save: Save) {
  const { phase, flags } = save
  const reading = phase === 'opening' || phase === 'closing'
  const afterMatch = phase !== 'opening' && phase !== 'brief'
  const lines = afterMatch ? chapter.closing : chapter.opening
  // Older editions may point into the middle of a different conversation.
  const savedLine = save.edition === storyVersion && lines[save.line] ? save.line : 0
  const line = reading ? savedLine : lines.length - 1
  const { choice } = chapter
  const selected = phase === 'response' && choice
    ? choice.options.find(o => flags[choice.key] === o.value)
    : undefined
  const cue = selected?.response ?? lines[line]
  let art = lines[0].art ?? 'radio'
  let { time, location } = chapter
  for (let i = 0; i <= line; i++) {
    art = lines[i].art ?? art
    time = lines[i].time ?? time
    location = lines[i].location ?? location
  }
  return {
    art: cue.art ?? art, time, location, cue, selected, reading,
    line, total: lines.length, body: hasBody(save.number, afterMatch),
  }
}

export function SceneReader({
  chapter, save, scene, voiceLevel, turnPage, leave,
}: {
  chapter: Chapter
  save: Save
  scene: ReturnType<typeof sceneAt>
  voiceLevel: number
  turnPage: (line: number) => void
  leave: () => void
}) {
  const { t } = useLanguage()
  const { reading, selected, cue, body, line, total } = scene
  const advance = reading && line < total - 1 ? () => turnPage(line + 1) : undefined
  const destination = save.phase === 'opening' ? t('Briefing')
    : save.phase === 'closing' && chapter.choice ? t('Choose')
    : save.number < chapterCount ? t('Chapter') + ' ' + (save.number + 1)
    : t('Finish')
  return (
    <div className="scene-reader">
      <Context key={line} chapter={chapter} save={save} line={line} />
      {selected && (
        <aside className="scene-context">
          <b>{t('Your choice')}</b> {t(catalogKey(selected.label))}
        </aside>
      )}
      <article className="dialogue" data-voice={cue.speaker} data-body={body}>
        <Voice
          key={save.id + save.number + save.phase}
          line={cue}
          level={voiceLevel}
          index={line}
          next={advance}
        />
        <div className="row">
          {reading && (
            <>
              <button className="bare" onClick={leave}>
                {t('Skip scene')}
              </button>
              <button
                className="bare previousLine"
                aria-label={t('Previous line')}
                disabled={visibleLimit(!line, 'position')}
                onClick={() => turnPage(line - 1)}
              >
                <Glyph name="previous" />
              </button>
              <small>
                {two(line + 1)} / {two(total)}
              </small>
            </>
          )}
          <button autoFocus className="primary" onClick={advance ?? leave}>
            {advance ? t('Continue') : destination} <Icon name="arrow" />
          </button>
        </div>
      </article>
    </div>
  )
}
