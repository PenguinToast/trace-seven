import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import { rigCopies } from '../../decisionLabels.ts'
import type { Action, Face } from '../../types.ts'
import { richText } from '../shared.tsx'
import { BoardCard } from './BoardCard.tsx'
import { hostedRows, hostedStatus } from './HostedCards.tsx'
import type { BoardControls } from './useTableControls.ts'
import './hostInspector.css'

function abilityCaption(label: string) {
  const [first, ...details] = label.split(' · ')
  const spend = /^Spend (.+?) to (.+)$/.exec(first)
  if (spend) details.unshift(spend[1].replace(' and ', ' + '))
  const effect = spend ? spend[2][0].toUpperCase() + spend[2].slice(1) : first
  return <>{richText(effect)}{!!details.length && <small>{richText(details.join(' · '))}</small>}</>
}

export function HostInspector({ host, controls }: { host: Face; controls: BoardControls }) {
  const { title, caption, text } = useLanguage()
  const { menu, control, pressed, disabled, breaks } = controls
  // Keep ambiguous plays and selected subroutines on normal card controls.
  // One distinct ability can sit in the footer. When two copies can act,
  // each gets its own button next to its name and remaining counters.
  const rows = hostedRows(host).map(({ face, parent }) => {
    const plays = menu.plays.get(face.uid)
    const ability = !breaks.picked.length && plays?.length === 1 && plays[0].kind === 'ability' ? plays[0] : undefined
    return { face, parent, ability }
  })
  const copies = rigCopies(rows.map(row => row.face))
  const active = rows.filter(row => row.ability)
  // Installing from Paule's Café is the host's ability, not the child's.
  const installs = menu.plays.get(host.uid)?.filter(a => a.kind === 'ability' && a.abilityMode === 'install')
  const footer = installs?.length === 1 ? { face: host, ability: installs[0] } : active.length === 1 ? active[0] : undefined
  function actionButton(face: Face, ability: Action) {
    const copy = copies.get(face.uid)
    const name = title(face) + (copy ? ' #' + copy : '')
    return <button className="primary hostAction" {...control(ability)} disabled={disabled}
      aria-label={name + ' · ' + text(caption(ability.label, face.id, ability.message))}
      onClick={e => { if (e.detail < 2) pressed(ability.key) }}>
      {face === footer?.face && rows.length > 1 && face !== host && name + ' · '}{abilityCaption(caption(ability.label, face.id, ability.message))}
    </button>
  }
  return (
    <div className="hostedTray">
      <div className="hostRows">
        {rows.map(({ face, parent, ability }) => {
          const nested = parent !== host
          const caption = [nested && 'On ' + title(parent), hostedStatus(face)].filter(Boolean).join('\n')
          return <div key={face.uid} data-nested={nested || undefined} data-source={!!ability || undefined}>
            <BoardCard face={face} controls={controls} owner={cards[face.id ?? '']?.side ?? 'runner'} inZone
              copyNumber={copies.get(face.uid)} hostCaption={caption} />
            {ability && footer?.face !== face && actionButton(face, ability)}
          </div>
        })}
      </div>
      {footer?.ability && actionButton(footer.face, footer.ability)}
    </div>
  )
}
