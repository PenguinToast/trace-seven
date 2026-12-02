import type { Heist } from '../heist/model.ts'
import { planFor, type Profile } from '../heist/plans.ts'
import { alternateFor } from '../heist/kits.ts'
import { breakerAdvice } from '../heist/lesson.ts'
import { title } from './heistCards.tsx'
import { Readout } from './table/Readout.tsx'
import { Glyph } from './icons.tsx'

// Only the reports in the Runner's public dossier may inform this advice.
export function iceAdvice(h: Heist, ice: Profile['ice']) {
  const { id, against } = breakerAdvice(h, ice)
  const alt = alternateFor(h, id)
  const options = title(id) + (alt ? ' or ' + title(alt) : '')
  return {
    against, options,
    help: 'Breaching R&D revealed the most common ice at Headquarters. 11 of the Corp’s 15 pieces of ice are ' + against +
      '. Equip ' + options + ' in the finale to break them. Other servers can use different ice.',
  }
}

export function FinaleIntel({ h, open }: { h: Heist; open?: () => void }) {
  const plan = planFor(h)
  const ice = h.dossier?.ice
  const advice = ice && iceAdvice(h, ice)
  const scout = h.stage === 2
  if (!plan && !advice && !scout) return null
  return <section className="finaleIntel" aria-label="Finale intel">
    {open ? <button className="bare raidIntel" onClick={open} aria-haspopup="dialog">
      View finale intel <Glyph name="arrow" /></button> : <small>What to expect at Headquarters</small>}
    {plan ? <div>
      <Readout className="heistTipLink" label={'Corp plan · ' + plan.title}
        help={'Your HQ breach revealed the Corp’s strategy at Headquarters. ' + plan.summary}>
        <Glyph name="hq" />Corp plan · {plan.title}
      </Readout>
      <span>{plan.counterplay}</span>
    </div> : scout && <div className="intelUnknown">Breach HQ to learn the Corp’s plan.</div>}
    {advice ? <div>
      <Readout className="heistTipLink" label={'Main ice · ' + advice.against} help={advice.help}>
        <Glyph name="rd" />Main ice · {advice.against} (11 of 15)
      </Readout>
      <span>Equip {advice.options} for the finale.</span>
    </div> : scout && <div className="intelUnknown">Breach R&amp;D to plan your breakers.</div>}
  </section>
}
