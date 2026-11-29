import type { Face } from '../../types.ts'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { title } from '../cards/names.ts'
import { faceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './hosted.css'

export function hostedRows(parent: Face) {
  const rows: { face: Face; parent: Face }[] = []
  function visit(host: Face) {
    for (const face of host.hosted ?? []) {
      rows.push({ face, parent: host })
      if (face.hosted) visit(face)
    }
  }
  visit(parent)
  return rows
}

export function hostedStatus(face: Face) {
  const state = face.hostedState === 'installed' ? 'Installed' : face.hostedState === 'held' ? 'Uninstalled' : ''
  return [state, face.facedown && 'Facedown'].filter(Boolean).join(' · ')
}

export function HostButton({ face, controls, inline }: { face: Face; controls: BoardControls; inline?: boolean }) {
  const rows = hostedRows(face)
  if (!rows.length) return null
  const first = rows[0].face
  const playable = rows.some(row => controls.menu.plays.has(row.face.uid))
  const count = rows.length + ' hosted card' + (rows.length === 1 ? '' : 's')
  // Matryoshka pays by flipping a hosted copy. Older recordings didn't
  // mark a spent copy as facedown to its owner, so keep the plain count.
  const faceup = face.id === 'matryoshka' && rows.every(r => r.face.hostedState === 'held')
    ? rows.filter(r => r.face.id && !r.face.facedown).length : undefined
  const note = faceup !== undefined ? faceup + ' of ' + rows.length + ' faceup · Refresh at Runner turn start'
    : rows.length === 1 ? [title(first), hostedStatus(first),
    ...cardStats(first).filter(s => s.count !== undefined).map(s => s.description)].filter(Boolean).join(' · ') :
    rows.slice(0, 3).map(row => title(row.face)).join(' · ') + (rows.length > 3 ? ' …' : '')
  return <button className={inline ? 'hostLink' : 'hostTab'} aria-haspopup="dialog"
    data-hosting={inline ? undefined : rows.map(row => row.face.uid).join(' ')}
    aria-label={'View ' + count + ' on ' + title(face)}
    data-faceup={faceup} aria-description={note}
    data-ready={playable || undefined} data-preview={(rows.length === 1 && faceArt(first)) || ''}
    data-action-note={note + ' · View ' + count}
    onClick={e => {
      e.stopPropagation()
      controls.inspect({ title: 'Hosted on ' + title(face), host: face, faces: rows.map(row => row.face) })
    }}>
    <StatGlyph kind="hosted" />
    {inline ? <span>{count}<small>{note}</small></span> :
      faceup === undefined ? rows.length : faceup + '/' + rows.length}
  </button>
}
