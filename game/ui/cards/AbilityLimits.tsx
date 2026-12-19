import { useLanguage } from '../i18n/language.tsx'
import { catalogKey, type Translate } from '../i18n/messages.ts'
import { useLayoutEffect, useRef } from 'react'
import type { AbilityStatus, Face } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { Glyph } from '../icons.tsx'
import './abilityLimits.css'

// Only the limit is spent. The rest of the card can still be used, and
// an unused limit doesn't guarantee the ability can be used right now.
type Scope = 'turn' | 'run'

function noteFor(limits: AbilityStatus[], scope: Scope, t: Translate) {
  const spent = scope === 'turn' ? 'Spent this turn' : 'Spent this run'
  const unused = scope === 'turn' ? 'Unused this turn' : 'Unused this run'
  return limits.map(({ label, used }) => t(catalogKey(label)) + ' · ' + t(used ? spent : unused)).join('\n')
}

export function abilityLimitNote({ turnLimits, runLimits }: Face, t: Translate) {
  const turn = turnLimits && noteFor(turnLimits, 'turn', t)
  const run = runLimits && noteFor(runLimits, 'run', t)
  return turn && run ? turn + '\n' + run : turn || run
}

export function AbilityLimitDetails({ face }: { face: Face }) {
  const { t } = useLanguage()
  const note = abilityLimitNote(face, t)
  return note ? <span className="ability-limit-detail">{note}</span> : null
}

export function AbilityNotches({ face }: { face: Face }) {
  return <>
    {face.turnLimits && <Notch scope="turn" limits={face.turnLimits} />}
    {face.runLimits && <Notch scope="run" limits={face.runLimits} />}
  </>
}

function Notch({ scope, limits }: { scope: Scope; limits: AbilityStatus[] }) {
  const state = limits.every(l => l.used) ? 'used' : limits.some(l => l.used) ? 'partial' : 'ready'
  const tab = useRef<HTMLSpanElement>(null)
  const rail = useRef<HTMLSpanElement>(null)
  const previous = useRef(state)
  useLayoutEffect(() => {
    const changed = previous.current !== state
    previous.current = state
    const el = tab.current
    // Stamp only a change on an existing card. No measurements, playback
    // delay, or simulated use when mounting a board or seeking a replay.
    if (!changed || !el || el.closest('.still, [data-seek]')) return
    const stamp = el.animate([
      { transform: scope === 'run' ? 'translateX(-6px) scaleX(.45)' : 'translateX(6px) scaleX(.35)' },
      { transform: scope === 'run' ? 'translateX(2px) scale(1.1,1.04)' : 'translateX(-2px) scale(1.1,1.04)', offset: .55 },
      { transform: 'none' },
    ], { duration: duration(265), easing: 'ease-out', id: 'boardFeedback' })
    const edge = rail.current?.animate([
      { transform: 'scaleY(.1)', opacity: 0 }, { opacity: 1, offset: .28 },
      { transform: 'scaleY(1)', opacity: 0 },
    ], { duration: duration(320), id: 'boardFeedback' })
    return () => {
      stamp.cancel()
      edge?.cancel()
    }
  }, [state, scope])
  if (!limits.length) return null
  return (
    <span className="ability-notch" data-state={state} data-scope={scope} aria-hidden="true">
      <span className="ability-notch-tab" ref={tab}>
        <Glyph name={scope === 'run' ? 'chevrons' : 'replay'} />
        <Glyph name="check" />
      </span>
      <span className="ability-notch-edge" ref={rail} />
    </span>
  )
}
