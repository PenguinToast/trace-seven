import type { Heist } from '../heist/model.ts'
import { planFor, type IceClass } from '../heist/plans.ts'
import { Readout } from './table/Readout.tsx'
import { Glyph } from './icons.tsx'

const classes = { barrier: 'barriers', 'code gate': 'code gates', sentry: 'sentries' }

export function iceReport(ice: IceClass) {
  return 'The R&D report covers the entire finale deck. 11 of its 15 pieces of ice are ' + classes[ice] + '.'
}

export function FinaleIntel({ h, open }: { h: Heist; open?: () => void }) {
  const plan = planFor(h)
  const ice = h.dossier?.ice
  const scout = h.job !== 'hq'
  if (!open && !plan && !ice && !scout) return null
  return <section className="finaleIntel" aria-label="Finale intel">
    {open ? <button className="bare raidIntel" onClick={open} aria-haspopup="dialog">
      View finale intel <Glyph name="arrow" /></button> : <small>Finale intel</small>}
    <div className="intelReports">
      {plan ? <Readout className="heistTipLink" label={'Corp plan · ' + plan.title}
        help={'HQ report. ' + plan.summary}>
        <Glyph name="hq" />{plan.title} · {plan.focus}
      </Readout> : <span className="intelUnknown"><Glyph name="hq" />{scout ? 'HQ breach reveals plan' : 'Plan unknown'}</span>}
      {ice ? <Readout className="heistTipLink" label={'Main ice · ' + classes[ice]} help={iceReport(ice)}>
        <Glyph name="rd" />{classes[ice][0].toUpperCase() + classes[ice].slice(1)} · 11 of 15
      </Readout> : <span className="intelUnknown"><Glyph name="rd" />{scout ? 'R&D breach reveals ice' : 'Ice unknown'}</span>}
    </div>
  </section>
}
