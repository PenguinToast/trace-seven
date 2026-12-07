import { useLanguage } from '../i18n/language.tsx'
import type { Face } from '../../types.ts'
import { displayKeywords } from './keywordText.tsx'
import { Glyph } from '../icons.tsx'
import { useFaceArt } from './presentation.ts'
import type { ChoiceEnd, LinkGroup } from './choiceLinks.ts'
import type { BoardControls } from './useTableControls.ts'
import './choiceLinks.css'

function Chain() {
  return <svg aria-hidden="true" viewBox="0 0 20 20" width="15" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
    <path d="M7 7H5a3.5 3.5 0 1 0 0 7h3m5-7h2a3.5 3.5 0 1 1 0 7h-3m-5-3.5h6" />
  </svg>
}

export function ChoiceBadge({ group, controls }: { group?: LinkGroup; controls: BoardControls }) {
  const { t } = useLanguage()
  const faceArt = useFaceArt()
  if (!group) return null
  const { key, label, links, portrait, note } = group
  const art = portrait && faceArt(portrait)
  const count = links.length
  return <button className="choiceBadge" data-choice={key} data-preview="" data-action-note={note}
    aria-label={t(count === 1 ? 'Inspect {0} link' : 'Inspect {0} links', { 0: count }) + ' · ' + label}
    aria-description={note} aria-haspopup="dialog"
    onClick={e => {
      e.stopPropagation()
      controls.inspect({ title: 'Active choices', faces: [], links: key })
    }}>
    <span className="choicePlate" aria-hidden="true">
      {art ? <img src={art} alt="" draggable={false} /> : <Chain />}
      <span>{label}</span>{count > 1 && <b>+{count - 1}</b>}
    </span>
  </button>
}

export function ChoiceInspector({ group, read }: { group?: LinkGroup; read: (f: Face) => void }) {
  const language = useLanguage()
  const { t } = language
  const faceArt = useFaceArt()
  if (!group) return <p>{t('This choice has expired.')}</p>
  function end({ name, location, face }: ChoiceEnd) {
    const art = face && faceArt(face)
    const printed = name
    const label = <span>{printed}{location && <small>{location}</small>}</span>
    return face && art ? <button className="bare" data-preview={art}
      aria-label={[t('Inspect') + ' ' + printed, location && location].filter(Boolean).join(' · ')} aria-haspopup="dialog" onClick={() => read(face)}>
      <img src={art} alt="" draggable={false} />{label}
    </button> : <span>{label}</span>
  }
  const { links, key } = group
  const first = links[0]
  const shared = links.length > 1 && key !== 'rail'
    ? first.from.key === key ? first.from : first.to
    : undefined
  return <div className="choiceInspector">
    {shared && <header>{end(shared)}<b>{links.length} {t('links')}</b></header>}
    {links.map(({ key: id, from, to, effect }, index) =>
      <div className="choicePair" key={id + '/' + index}>
        {shared
          ? <div>{end(from.key === key ? to : from)}</div>
          : <div className="choiceBoth">{end(from)}<Glyph name="arrow" />{end(to)}</div>}
        <p>{displayKeywords(effect, undefined, language)}</p>
      </div>)}
  </div>
}
