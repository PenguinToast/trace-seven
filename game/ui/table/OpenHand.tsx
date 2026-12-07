import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import { rival } from '../../protocol.ts'
import type { Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { capitalize, useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'

const isAgenda = (f: Face) => f.id && cards[f.id].type === 'agenda'

export function AgendaValue({ face }: { face: Face }) {
  return isAgenda(face) && <span className="openHandValue"><Glyph name="points" />{cards[face.id!].points}</span>
}

export function OpenHand({ controls, compact }: { controls: BoardControls; compact?: boolean }) {
  const { title, t } = useLanguage()
  const faceArt = useFaceArt()
  const { v, inspect } = controls
  const opponent = rival(v.side)
  const faces = v[opponent].hand
  const name = t(capitalize(opponent) + ' hand')
  const agendas = faces.filter(isAgenda).length
  const summary = opponent === 'corp'
    ? t(agendas + (agendas === 1 ? ' agenda' : ' agendas'))
    : t(faces.length + (faces.length === 1 ? ' card' : ' cards'))
  const heading = name + ' · ' + summary
  const peek = (detail?: Face) => inspect({ title: heading, faces, detail, side: opponent })
  const button = (
    <button className={compact ? 'peekHand bare' : 'bare'} aria-haspopup="dialog" onClick={() => peek()}
      aria-label={t('View') + ' ' + heading}>
      {compact ? name : heading}<Glyph name="launch" />
    </button>
  )
  if (compact) return button
  const shown = faces.length <= 6 ? faces : faces.slice(0, 5)
  return <section className="openHand" aria-label={t('Open hand')}>
    {button}
    <div>
      {shown.map(f => (
        <button key={f.uid} className="bare" data-uid={f.uid} data-preview={faceArt(f)}
          aria-haspopup="dialog" aria-label={t('Inspect') + ' ' + title(f) + (isAgenda(f) ? ', ' + t('agenda') : '')}
          onClick={() => peek(f)}>
          <img src={faceArt(f)} alt="" />
          <AgendaValue face={f} />
        </button>
      ))}
      {faces.length > shown.length && <button className="bare" aria-label={t('View all ' + faces.length + ' cards')}
        aria-haspopup="dialog" onClick={() => peek()}>+{faces.length - shown.length}</button>}
    </div>
  </section>
}
