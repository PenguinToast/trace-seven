import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { cast, chapterCount, getChapter, type Line } from '../../story/index.ts'
import { Icon } from '../icons.tsx'
import { Modal, two } from '../shared.tsx'
import type { StartSolo } from '../navigation.ts'
import type { Save } from './save.ts'
import { hasBody, Voice } from './dialogue.tsx'
import { MissionStory, milestone } from './mission.tsx'
import { Replays } from './speech.tsx'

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

export function Journal({
  save, journal, read, line, voiceLevel, solo, restart,
}: {
  save: Save
  journal: number
  read: (page: number) => void
  line: number
  voiceLevel: number
  solo: StartSolo
  restart: () => void
}) {
  const { number, flags, phase } = save
  const chapter = getChapter(journal, flags, save.outcomes?.[journal])
  const { choice } = chapter
  const response = choice?.options.find(o => flags[choice.key] === o.value)
  const past = journal < number || phase === 'end'
  const after = past || !['opening', 'brief'].includes(phase)
  const beforeMatch = !past && phase === 'opening' ? chapter.opening.slice(0, line + 1) : chapter.opening
  const afterMatch = !after ? [] : !past && phase === 'closing' ? chapter.closing.slice(0, line + 1) : chapter.closing
  // The cast on each journal page reflects what the reader knew then.
  const introduced = (key: string) =>
    key === 'Iara' ||
    key === 'Beto' ||
    (key === 'Luz' && journal > 2) ||
    (key === 'Celia' && journal > 3) ||
    [...beforeMatch, ...afterMatch].some((l) => l.speaker === key && !l.anonymous)
  return (
    <Modal close={() => read(0)}>
      <small>Chapter journal</small>
      <ChoiceGroup value={journal} className="journal-pages">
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
      </ChoiceGroup>
      <h2 key={journal}>{chapter.title}</h2>
      <small>
        {chapter.time} · {chapter.location}
      </small>
      <div className="journal-recap" key={'recap-' + journal}>
        <h3>{journal === 1 ? 'Where it starts' : 'Story so far'}</h3>
        <p>{chapter.recap}</p>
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
      {past && (
        <button
          onClick={() =>
            solo({ chapter: journal, side: chapter.side, flags, level: chapter.level, runId: 'practice' })
          }
        >
          Replay mission in practice
        </button>
      )}
      <Replays key={journal} level={voiceLevel}>
        <Passage label="Before the match" body={hasBody(journal, false)} lines={beforeMatch} />
        {(after || phase === 'brief') && (
          <div className={'journal-match ' + chapter.side}>
            <MissionStory chapter={chapter} journal />
            {after && (
              <div className="resolution" data-voice={chapter.winLine.speaker}>
                <h3>{milestone(chapter.mission, save.outcomes?.[journal])}</h3>
                <Voice line={chapter.winLine} />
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
        <button className="bare" onClick={restart}>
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
  )
}
