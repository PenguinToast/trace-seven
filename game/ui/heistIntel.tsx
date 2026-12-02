import type { Heist } from '../heist/model.ts'
import { planFor, type IceClass } from '../heist/plans.ts'
import { gridShift, gridStrength } from '../heist/routes.ts'
import { Readout } from './table/Readout.tsx'
import { Glyph } from './icons.tsx'

const classes = { barrier: 'barriers', 'code gate': 'code gates', sentry: 'sentries' }
export const iceName = (ice: IceClass) => classes[ice][0].toUpperCase() + classes[ice].slice(1)

export function GridReport({ h }: { h: Heist }) {
  const shift = gridShift(h)
  if (!shift || h.job !== 'hq') return null
  return <Readout className="heistTipLink" label="Finale ice strength"
    help="Your last raid diverted power to the other connected site. The strength change lasts for the whole finale, even if the Corp loses its upgrade.">
    <Glyph name="runner" />{iceName(shift.cut)} −{gridStrength} · {iceName(shift.boosted)} +{gridStrength} strength
  </Readout>
}

export function iceReport(ice: IceClass) {
  return 'The R&D report covers the entire finale deck. 11 of its 15 pieces of ice are ' + classes[ice] + '.'
}

export function FinaleIntel({ h, open }: { h: Heist; open?: () => void }) {
  const plan = planFor(h)
  const ice = h.dossier?.ice
  const scout = h.job !== 'hq'
  if (!open && !plan && !ice && !scout && !gridShift(h)) return null
  return <section className="finaleIntel" aria-label="Finale intel">
    {open ? <button className="bare raidIntel" onClick={open} aria-haspopup="dialog">
      View finale intel <Glyph name="arrow" /></button> : <small>Finale intel</small>}
    <div className="intelReports">
      {plan ? <Readout className="heistTipLink" label={'Corp plan · ' + plan.title}
        help={'HQ report. ' + plan.summary}>
        <Glyph name="hq" />{plan.title} · {plan.focus}
      </Readout> : <span className="intelUnknown"><Glyph name="hq" />{scout ? 'HQ breach reveals plan' : 'Plan unknown'}</span>}
      {ice ? <Readout className="heistTipLink" label={'Main ice · ' + classes[ice]} help={iceReport(ice)}>
        <Glyph name="rd" />{iceName(ice)} · 11 of 15
      </Readout> : <span className="intelUnknown"><Glyph name="rd" />{scout ? 'R&D breach reveals ice' : 'Ice unknown'}</span>}
      <GridReport h={h} />
    </div>
  </section>
}
