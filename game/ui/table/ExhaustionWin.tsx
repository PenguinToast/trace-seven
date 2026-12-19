import { useId } from 'react'
import type { View } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import './exhaustionWin.css'

const slot = 'M-93 -140H93L100 -133V133L93 140H-93L-100 133V-133Z'
const corners = 'M-100 -99V-133L-93 -140H-60 M60 -140H93L100 -133V-99 M100 99V133L93 140H60 M-60 140H-93L-100 133V99'

// One failed read. A multi-card draw can fail with cards still in R&D,
// so the picture shows only the reader, never the deck or its contents.
export function ExhaustionWin({ view }: { view: View }) {
  const { t } = useLanguage()
  const id = useId()
  return <>
    <svg className="vaultAisle" viewBox="-800 -450 1600 900" preserveAspectRatio="none">
      <defs>
        <g id={id + 'rack'}>
          <path fill="#071323" stroke="#30516a" d="M288 -218L414 -312V312L288 218Z" />
          <path fill="#12273a" d="M401 -287H414V299H401Z M289 -208L303 -215V213L289 208Z" />
          <path fill="none" stroke="#274052" strokeWidth="3" d="M308 -180L393 -228V230L308 180Z M310 -108L393 -138M310 -36L393 -46M310 36L393 46M310 108L393 138" />
          <path stroke="#65a9bc" strokeWidth="3" d="M318 -158V-149 M318 -139V-136 M318 -87V-73 M318 -15V-12 M318 -7V0 M318 59V67 M318 72V76 M318 134V139" />
          <path stroke="#b6edf9" strokeWidth="4" d="M300 -242L403 -325M300 242L403 325" />
          <path stroke="#70c8df" strokeOpacity=".21" strokeWidth="20" d="M300 -242L403 -325M300 242L403 325" />
        </g>
      </defs>
      {[-1, 1].map(side => <g key={side} transform={`scale(${side} 1)`}>
        {[.46, .68, 1, 1.47, 2.16].map(s =>
          <use key={s} href={'#' + id + 'rack'} transform={`scale(${s})`} />)}
        <path fill="none" stroke="#375876" d="M143 -142L450 -450M145 145L450 450 M126 250L227 450 M0 285H347 M0 360H432" />
      </g>)}
    </svg>
    <div className="victoryHero vaultReader">
      <svg viewBox="-125 -170 250 340">
        <defs>
          <linearGradient id={id + 'steel'} x2="0" y2="1">
            <stop stopColor="#567689" /><stop offset=".23" stopColor="#112539" />
            <stop offset=".8" stopColor="#091a2a" /><stop offset="1" stopColor="#345366" />
          </linearGradient>
        </defs>
        <path fill={`url(#${id}steel)`} stroke="#648897" d="M-96 -160H96L119 -137V-55L114 -50V50L119 55V137L96 160H-96L-119 137V55L-114 50V-50L-119 -55V-137Z" />
        <path fill="#050d17" d="M-94 -149H94L108 -135V135L94 149H-94L-108 135V-135Z" />
        <path fill="none" stroke="#418395" d={slot} />
        <path fill="none" stroke="#adeafb" strokeWidth="2" d={corners} />
        <path stroke="#356982" strokeWidth="6" strokeDasharray="1 5" d="M-93 -84V84 M93 -84V84" />
        <path stroke="#99ebff" strokeWidth="3" d="M-16 -153H16 M-16 153H16" />
        <circle fill="none" stroke="#386787" r="45" />
        <path stroke="#7cb1cc" d="M-53 0H-40 M53 0H40 M0 -53V-40 M0 53V40 M-6 0H6 M0 -6V6" />
      </svg>
      <div className="vaultScan" />
      <svg className="vaultFault" viewBox="-125 -170 250 340" fill="none">
        <path stroke="#ff3040" strokeWidth="13" strokeOpacity=".17" d={slot} />
        <path stroke="#ff534e" strokeWidth="2" d={slot} />
        <path stroke="#ffbfa2" strokeWidth="3" d={corners} />
        <path stroke="#ff7560" strokeWidth="4" d="M-16 -153H16 M-16 153H16" />
        <circle r="45" fill="#320e1a" stroke="#ff604f" strokeWidth="2" />
        <circle r="54" stroke="#ff684a" strokeWidth="5" strokeDasharray="1 6" />
        <path stroke="#ffbfa2" strokeWidth="7" d="M-19 -19L19 19 M-19 19L19 -19" />
        {view.failedDraw && view.failedDraw > view.corp.deck ? <>
          <text textAnchor="middle" y="-83" fill="#a6cada" fontWeight="bold" fontSize="28">{t('R&D')}</text>
          <text textAnchor="middle" y="105" fontWeight="bold" fontSize="34" fill="#a6cada">
            {view.corp.deck}<tspan fill="#a293aa"> / </tspan><tspan fill="#ff876c">{view.failedDraw}</tspan>
          </text>
        </> : null}
      </svg>
      <strong className="victoryCaption">{t('R&D exhausted')}</strong>
    </div>
  </>
}
