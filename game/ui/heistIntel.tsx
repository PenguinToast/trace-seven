import { catalogKey, type Translate } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import type { Heist } from '../heist/model.ts'
import { iceName, planFor, type IceClass } from '../heist/plans.ts'
import { gridShift, gridStrength } from '../heist/routes.ts'
import { Readout } from './table/Readout.tsx'
import { Glyph } from './icons.tsx'
import { StatGlyph } from './cards/CardTokens.tsx'

export { iceName }

export function GridReport({ h, compact }: { h: Heist; compact?: boolean }) {
  const { t } = useLanguage()
  const shift = h.job === 'hq' && gridShift(h)
  if (!shift) return null
  const cut = t(iceName(shift.cut)), boosted = t(iceName(shift.boosted))
  // The tracker is itself a button that opens the full mission briefing.
  if (compact) return <span className="raidGrid">
    <span className="raidGridLabel"><StatGlyph kind="strength" /><span>{t('Ice strength')}</span></span>
    <span>{boosted} <b>+{gridStrength}</b></span>
    <span>{cut} <b>−{gridStrength}</b></span>
  </span>
  return <Readout className="heistTipLink" label={t('Finale ice strength')}
    help={t('Your last raid diverted power to the other connected site. The strength change lasts for the whole finale, even if the Corp loses its upgrade.')}>
    <Glyph name="runner" />{cut} −{gridStrength} · {boosted} +{gridStrength} {t('strength')}
  </Readout>
}

export function iceReport(ice: IceClass, t: Translate) {
  return t('The R&D report covers the entire finale deck. 11 of its 15 pieces of ice are {type}.', { type: t(catalogKey(iceName(ice).toLowerCase())) })
}

export function FinaleIntel({ h, open }: { h: Heist; open?: () => void }) {
  const { t, names } = useLanguage()
  const plan = planFor(h, { t, names })
  const ice = h.dossier?.ice
  const scout = h.job !== 'hq'
  if (!open && !plan && !ice && !scout && !gridShift(h)) return null
  return <section className="finaleIntel" aria-label={t('Finale intel')}>
    {open ? <button className="bare raidIntel" onClick={open} aria-haspopup="dialog">
      {t('View finale intel')} <Glyph name="arrow" /></button> : <small>{t('Finale intel')}</small>}
    <div className="intelReports">
      {plan ? <Readout className="heistTipLink" label={t('Corp plan') + ' · ' + t(plan.title)}
        help={t('HQ report.') + ' ' + plan.summary}>
        <Glyph name="hq" />{t(plan.title)} · {t(plan.focus)}
      </Readout> : <span className="intelUnknown"><Glyph name="hq" />{t(scout ? 'HQ breach reveals plan' : 'Plan unknown')}</span>}
      {ice ? <Readout className="heistTipLink" label={t('Main ice') + ' · ' + t(catalogKey(iceName(ice).toLowerCase()))} help={iceReport(ice, t)}>
        <Glyph name="rd" />{t(iceName(ice))} {t('· 11 of 15')}
      </Readout> : <span className="intelUnknown"><Glyph name="rd" />{t(scout ? 'R&D breach reveals ice' : 'Ice unknown')}</span>}
      <GridReport h={h} />
    </div>
  </section>
}
