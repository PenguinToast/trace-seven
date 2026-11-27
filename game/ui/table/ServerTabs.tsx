import type { Action } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import type { installIntent } from './InstallPreference.tsx'
import { priceLabel } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './serverTabs.css'

function destinationLabel(a: Action) {
  const verb = a.kind === 'run' ? 'Run'
    : a.replaces?.length ? 'Replace'
    : a.kind === 'play' || a.installCost != null ? 'Install'
    : 'Select'
  const price = priceLabel(a)
  return <span>
    {a.kind === 'run' && <><Glyph name="up" /> </>}{verb}
    {price && ' · ' + price}
    {a.kind === 'run' && !!a.clickCost && <> · {a.clickCost}<Glyph name="diamond" /></>}
  </span>
}

type Props = {
  controls: BoardControls
  name: string
  dest?: Action
  install: ReturnType<typeof installIntent>
  pile: boolean
  running: boolean
}

// The section handles primary clicks and drops. Its name button provides
// the same action to keyboard users. Only optional trash is a second target.
export function ServerTabs({ controls, name, dest, install, pile, running }: Props) {
  const { drag, setDrag, setTarget, chooseInstall, zone, v } = controls
  if (dest && install) {
    return <div className="siteEdge installActions" title={install.hint}>
      <span className="siteVerb" aria-hidden="true">{install.label}</span>
      {install.secondary && (
        <button
          className="manageInstall"
          aria-label={install.secondary + ' · ' + name}
          aria-description={install.manage}
          title={install.manage}
          aria-haspopup="dialog"
          onClick={e => {
            e.stopPropagation()
            if (e.detail <= 1) chooseInstall(dest)
          }}
          onDragEnter={e => {
            if (drag && drag === dest.card) e.currentTarget.classList.add('dragOver')
          }}
          onDragLeave={e => e.currentTarget.classList.remove('dragOver')}
          onDrop={e => {
            if (!drag || drag !== dest.card) return
            e.preventDefault()
            e.stopPropagation()
            e.currentTarget.classList.remove('dragOver')
            setDrag('')
            setTarget('')
            chooseInstall(dest)
          }}
        >{install.secondary}</button>
      )}
    </div>
  }
  if (!dest && !pile && !running) return null
  // A decision on the attacked server takes precedence over its status.
  return <div className="siteEdge" aria-hidden="true">
    {dest ? <span className="siteVerb">{destinationLabel(dest)}</span>
      : pile ? <span className="siteVerb discardCue">
          {zone?.discard === 'corp' ? 'Choosing' : (
            <span>{v.phase === 'choice' ? 'Choose' : 'Plays'} <Glyph name="launch" /></span>
          )}
        </span>
      : <span className="siteVerb runningTab">Running</span>}
  </div>
}
