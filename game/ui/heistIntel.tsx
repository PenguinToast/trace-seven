import type { Translate } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import type { Heist } from '../heist/model.ts'
import { planFor, type IceClass } from '../heist/plans.ts'
import { gridShift, gridStrength } from '../heist/routes.ts'
import { Readout } from './table/Readout.tsx'
import { Glyph } from './icons.tsx'

const classes = { barrier: 'barriers', 'code gate': 'code gates', sentry: 'sentries' }
export const iceName = (ice: IceClass) => classes[ice][0].toUpperCase() + classes[ice].slice(1)

export function GridReport({ h }: { h: Heist }) {
  const { t } = useLanguage()
  const shift = gridShift(h)
  if (!shift || h.job !== 'hq') return null
  return <Readout className="heistTipLink" label={t('Finale ice strength')}
    help="Your last raid diverted power to the other connected site. The strength change lasts for the whole finale, even if the Corp loses its upgrade.">
    <Glyph name="runner" />{t(iceName(shift.cut))} −{gridStrength} · {t(iceName(shift.boosted))} +{gridStrength} {t('strength')}
  </Readout>
}

export function iceReport(ice: IceClass, t: Translate) {
  return t('The R&D report covers the entire finale deck. 11 of its 15 pieces of ice are {type}.', { type: t(classes[ice]) })
}

export function FinaleIntel({ h, open }: { h: Heist; open?: () => void }) {
  const { t } = useLanguage()
  const plan = planFor(h)
  const ice = h.dossier?.ice
  const scout = h.job !== 'hq'
  if (!open && !plan && !ice && !scout && !gridShift(h)) return null
  return <section className="finaleIntel" aria-label={t('Finale intel')}>
    {open ? <button className="bare raidIntel" onClick={open} aria-haspopup="dialog">
      {t('View finale intel')} <Glyph name="arrow" /></button> : <small>{t('Finale intel')}</small>}
    <div className="intelReports">
      {plan ? <Readout className="heistTipLink" label={t('Corp plan') + ' · ' + t(plan.title)}
        help={t('HQ report.') + ' ' + t(plan.summary)}>
        <Glyph name="hq" />{t(plan.title)} · {t(plan.focus)}
      </Readout> : <span className="intelUnknown"><Glyph name="hq" />{t(scout ? 'HQ breach reveals plan' : 'Plan unknown')}</span>}
      {ice ? <Readout className="heistTipLink" label={t('Main ice') + ' · ' + t(classes[ice])} help={iceReport(ice, t)}>
        <Glyph name="rd" />{t(iceName(ice))} {t('· 11 of 15')}
      </Readout> : <span className="intelUnknown"><Glyph name="rd" />{t(scout ? 'R&D breach reveals ice' : 'Ice unknown')}</span>}
      <GridReport h={h} />
    </div>
  </section>
}
