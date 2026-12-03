import type { ReactNode } from 'react'
import type { Action, Funding } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { richText, text } from '../shared.tsx'
import { cardLocations, fundingName } from './choiceLabels.ts'
import { useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './fundingPanel.css'

type Source = Funding['sources'][number]

export function FundingPanel({ payment, board, actions, log }: {
  payment: Funding; board: BoardControls; actions: Action[]; log: ReactNode
}) {
  const faceArt = useFaceArt()
  const { v, control, pressed, disabled, preview, open } = board
  const { reason, sources, cost, restriction } = payment
  const places = cardLocations(v)
  const name = (s: Source) => s.kind === 'pool' ? 'Pool' : s.kind === 'run' ? 'Run credits'
    : (s.uid && fundingName(v, s.uid, places)) || 'Card'
  const at = sources.findIndex(s => s.assigned == null)
  if (at < 0) return null
  const source = sources[at]
  const label = name(source)
  const assigned = sources.slice(0, at).filter(s => s.assigned)
  const next = sources.slice(at + 1)
  const later = next.reduce((sum, s) => sum + s.total, 0)
  const ready = assigned.reduce((sum, s) => sum + s.assigned!, 0)
  const remaining = cost - ready
  const min = Math.max(0, remaining - later)
  const note = source.kind === 'run' ? 'Expires after run' : source.recurring ? 'Recurring'
    : source.trashOnEmpty && source.total <= remaining ? 'Trashed when empty' : undefined
  function spend(a: Action) {
    if (typeof a.mode !== 'number') return null
    const rest = remaining - a.mode
    const title = a.mode ? 'Use ' + a.mode + '₡' : 'Skip'
    const outcome = !rest ? 'Pays in full'
      : next.length === 1 ? (next[0].kind === 'pool' ? 'Pool' : 'Card') + ' pays ' + rest + '₡'
      : rest === later ? 'Use all left' : rest + '₡ to go'
    const empties = [
      ...(a.mode === source.total ? [source] : []),
      ...(rest === later ? next : []),
    ].filter(s => s.trashOnEmpty).map(name)
    return <button key={a.key} {...control(a)} onClick={() => pressed(a.key)}
      data-empties={!!empties.length || undefined}
      aria-description={empties.length ? 'Empties ' + empties.join(', ') : undefined}
      aria-label={text(title + (a.mode ? ' from ' : ' ') + label + ' · ' + outcome)}>
      <b>{richText(title)}</b><span>{richText(outcome)}</span>
    </button>
  }
  const many = actions.length > 9
  return <section className="fundingPanel" aria-label="Choose credit sources">
    <header><b>{reason}</b><span>{richText(ready ? remaining + '₡ left' : 'Pay ' + cost + '₡')}</span>{log}</header>
    <div className="fundingMeter" aria-hidden><i style={{ width: (ready / cost * 100) + '%' }} /></div>
    <div key={at} className="fundingSource" aria-live="polite">
      {source.uid && v.focus
        ? <button className="bare" {...preview.link(undefined, source.uid)} data-preview={faceArt(v.focus)}
            aria-label={'Inspect ' + label} onClick={() => open('detail')}>{label} <Glyph name="info" /></button>
        : <b>{label}</b>}
      <span>{richText([source.total + '₡ available', note, min && 'Use at least ' + min + '₡'].filter(Boolean).join(' · '))}</span>
    </div>
    {actions.length > 0 && <fieldset disabled={disabled}>
      <div className="fundingOffers">
        {(many ? [actions[0], actions[actions.length - 1]] : actions).map(spend)}
      </div>
      {many && <details key={board.decisionId}><summary>Other amounts</summary>
        <div className="fundingOffers">{actions.slice(1, -1).map(spend)}</div>
      </details>}
    </fieldset>}
    {restriction && <b className="fundingRestriction">{restriction === 'stealth' ? 'Stealth credits only' : 'Credit pool locked'}</b>}
    {sources.length > 2 && <div className="fundingLine">
      <b>{richText(ready + ' of ' + cost + '₡ assigned')}</b>
      <span>{ready ? richText(assigned.map(s => name(s) + ' ' + s.assigned + '₡').join(' · '))
        : (sources.length - at) + ' sources left'}</span>
    </div>}
    <div className="fundingLine">
      <b>{next.length === 1 ? 'Rest from' : 'Next'}</b>
      <span>{richText(next.map(s => {
        const warn = s.trashOnEmpty && s.total <= remaining ? ' · trashed when empty' : ''
        return name(s) + ' (' + s.total + '₡' + warn + ')'
      }).join(' · '))}</span>
    </div>
  </section>
}
