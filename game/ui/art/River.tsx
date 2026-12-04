import { useId } from 'react'
import { cityArt } from './sources.ts'
import { Projection } from './Projection.tsx'
import { Wake } from './Wake.tsx'
import { RiverRail } from './RiverRail.tsx'
import { glow, traffic, water } from './cityArt.tsx'
import * as styles from './river.module.css'

// Lift only the painted silhouettes. The far shore, cables and wake are
// separate so the water and rail stay still when the load passes in front.
function Crane({ dusk, art }: { dusk: boolean; art: string }) {
  const aperture = useId(), load = useId()
  return <>
    <defs>
      <clipPath id={aperture}>
        <path d={dusk ? 'M185 45L233 12H266V310H177Z' : 'M136 43L200 53H220V300H136Z'} />
      </clipPath>
      <clipPath id={load}>
        <path clipRule="evenodd" d={dusk
          ? `M212 165L214 165L215.5 168L219 168L220 170L223 168L224 169L226.5 167L227 164H229V168L230 169
              V174L229.5 175L231 181L232.3 182L233.3 188L240.5 189V208.1L223 209L199 208.5V188L206 187.5
              L207 181.5H209L211.5 175L210.5 170L212 167Z M217.5 175H223.5L220 183Z M212 179L214 182H211Z
              M211 183.5H216V186H212L210 187Z M227 179L228.5 182H227Z M224 183.5H229L230 188H228V185H224Z`
          : `M163.5 115L166 111H174L176 109.5L187 113Q192 121 187 135L185 138L180 139L179 143
              Q173 150 177 153Q180 153 180 146Q184 147 182 154Q176 162 171.5 154Q169 148 175 143
              L174.5 139L168 138L164 133Z`} />
      </clipPath>
    </defs>
    <g clipPath={'url(#' + aperture + ')'}>
      <g className={styles.riverSwing} data-loaded={dusk || undefined}>
        <g className={styles.riverHoist}>
          <path stroke={dusk ? '#221b2e' : '#251e1c'} strokeWidth={dusk ? 1 : 1.25}
            d={dusk ? 'M212 -60V169M214 -60V169M227 -60V169M229 -60V169' :
              'M167 -60V114M173 -60V113M175 -60V112M183 -60V113M187 -60V116'} />
          <use href={art} clipPath={'url(#' + load + ')'} />
          {dusk ? <circle className={styles.riverBeacon} cx="238" cy="191" r="1.2" fill="#ff9b5e" /> : <g className={styles.riverChain}>
            <path stroke="#332621" strokeWidth="2.6" d="M177 156V191" />
            <path stroke="#ae6a35" strokeDasharray="1.5 2" d="M178 157V191" />
          </g>}
        </g>
      </g>
    </g>
  </>
}

function Launch({ dusk, art }: { dusk: boolean; art: string }) {
  const hull = useId()
  const x = dusk ? 477 : 462, y = dusk ? 404 : 431
  return <Wake boat="river" className={styles.riverLaunch}>
    <g transform={`rotate(${dusk ? -24 : -43}) translate(${-x} ${-y})`}>
      <clipPath id={hull}>
        <path d={dusk ? 'M467.5 399.5L471 400L473 399L484 403L486 405L485 409L480 409L470 404Z'
          : 'M456 425L460 425L467.5 431L468.5 436L465 439L457 432Z'} />
      </clipPath>
      <use href={art} clipPath={'url(#' + hull + ')'} />
    </g>
  </Wake>
}

export function River({ dusk }: { dusk: boolean }) {
  const painting = useId(), reveal = useId(), soften = useId()
  const src = cityArt[dusk ? 'river-dusk' : 'river-dawn']
  return <>
    {dusk ? <>
      {traffic('M401 26 C522 28 610 57 549 68 Q520 78 441 82', '#fff7cb', 6.8, 3.5)}
      {glow(389, 98, 67, 168, '#ff4225', 4.7)}
      {water(334, 144, 106, 270)}
      {water(589, 458, 151, 54)}
      {glow(53, 113, 57, 62, '#ff7622', 5.9)}
      {glow(687, 397, 33, 28, '#ffbc62', 3.2)}
    </> : <>
      {traffic('M247 151 C239 163 156 169 171 180', '#fff1be', 5.7, 8)}
      {glow(391, 111, 75, 47, '#ffbc48', 5.1)}
      {water(353, 134, 94, 190)}
      {water(589, 439, 106, 73)}
      {glow(620, 357, 31, 23, '#ffb054', 4.1)}
    </>}
    <Projection screen={dusk ? 'night' : 'day'} />
    <svg className={styles.riverScene} data-light={dusk ? 'dusk' : 'dawn'} viewBox="0 0 768 512" preserveAspectRatio="none">
      <defs>
        <image id={painting} href={src.painting} width="768" height="512" />
        <filter id={soften}><feGaussianBlur stdDeviation="2.4" /></filter>
        <mask id={reveal}>
          <g filter={'url(#' + soften + ')'} fill="white">
            <path d={dusk ? 'M206 32L235 14V154L247 183V217H192V181L206 156Z' :
              'M161 55H193V144L183 161V198H169V161L157 147Z'} />
            <path d={dusk ? 'M454 386Q536 397 585 461V501Q533 432 454 414Z' :
              'M443 413Q510 426 590 521H463Q500 479 443 437Z'} />
          </g>
        </mask>
      </defs>
      <image href={src.empty} width="768" height="512" mask={'url(#' + reveal + ')'} />
      <RiverRail dusk={dusk} empty={src.empty} />
      <Crane dusk={dusk} art={'#' + painting} />
      <Launch dusk={dusk} art={'#' + painting} />
    </svg>
  </>
}
