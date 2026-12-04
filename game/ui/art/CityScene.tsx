import { useId } from 'react'
import { Projection } from './Projection.tsx'
import { Wake } from './Wake.tsx'
import { River } from './River.tsx'
import { Floodplain } from './Floodplain.tsx'
import { Underway } from './Underway.tsx'
import { glow, box, traffic, water } from './cityArt.tsx'
import { Clouds, Rooftop } from './HarborAir.tsx'
import { SafehouseRail } from './SafehouseRail.tsx'
import type { District } from '../../heist/routes.ts'
import { SceneFrame } from './SceneFrame.tsx'
import { districtArt } from './painting.ts'
import { cityArt } from './sources.ts'
import * as styles from './cityScene.module.css'

// The crossing sits behind the reader, between the roof and the far shore.
function Launch({ dusk }: { dusk: boolean }) {
  const hull = useId()
  return <div className={styles.cityCrossing} style={box(dusk ? 199 : 260, dusk ? 302 : 285, dusk ? 450 : 373, 36)}>
    <svg viewBox="0 0 400 36" preserveAspectRatio="none">
      <clipPath id={hull}>
        <path d="M25 66L44 66V58H55V60L63 59V50L72 49V45H77V48L87 47L96 50L90 54V66H103L105 61H117L120 65L136 69L133 77L33 76Z" />
      </clipPath>
      <Wake boat="harbor" className={styles.harborPass}>
        <path d="M3 21H40L35 23H8ZM11 24H30V25H13Z" fill="#302238" opacity=".39" />
        <g transform="scale(.36 .42) translate(-22 -27)">
          <image clipPath={'url(#' + hull + ')'} x="-954" y="-464" width="1536" height="1024"
            href={cityArt['safehouse-dawn'].painting} style={{ filter: dusk ? 'brightness(.56) hue-rotate(-37deg)' : 'brightness(.8)' }} />
          <path d="M66 54H72M78 54H84M101 66H110" stroke="#ffd178" strokeWidth="2" opacity={dusk ? 1 : .67} />
          <path d="M81 46V28M76 33H88" stroke="#413437" strokeWidth="2" />
        </g>
      </Wake>
    </svg>
  </div>
}

// The pulse follows the painted interface cable. Its return lights the keys,
// then the glass. Confine the bright part to the perspective of each screen.
function Terminal({ dusk }: { dusk: boolean }) {
  const id = useId()
  return <svg className={styles.cityTerminal} viewBox="0 0 768 512" preserveAspectRatio="none">
    <clipPath id={id}>
      <path d={dusk ? 'M277 362L327 367L313 398L263 394Z' : 'M326 378L361 378L345 410L311 410Z'} />
    </clipPath>
    <path className={styles.cityLink} pathLength="100" fill="none" stroke="#ffe49a" strokeWidth=".95"
      d={dusk ? 'M294 431Q338 439 327 402' : 'M258 324Q234 360 279 371Q299 377 307 403'} />
    <g clipPath={'url(#' + id + ')'}>
      <g transform={dusk ? 'matrix(.96 .08 -.45 1 277 361)' : 'matrix(.8 0 -.47 1 326 377)'}>
        <g className={styles.cityGlassSweep} fill={dusk ? '#ff9893' : '#ffd178'}>
          <rect width="58" height="16" opacity=".15" />
          <path d="M0 16H55V17H0Z" opacity=".63" />
        </g>
        <path className={styles.cityKeystroke} stroke="#ffdb94" strokeWidth="1.3" d="M3 5H18M3 8H30M3 11H10M3 14H18" />
      </g>
    </g>
  </svg>
}

function Safehouse({ dusk }: { dusk: boolean }) {
  return dusk ? <>
    <SafehouseRail dusk />
    <Clouds scene="dusk" />
    {glow(582, 114, 96, 205, '#ff664f', 4.8)}
    {water(480, 283, 137, 91)}
    {water(289, 278, 62, 62)}
    <Projection screen="evening" />
    <Launch dusk />
    <Rooftop dusk />
    <Terminal dusk />
    {glow(294, 387, 79, 58, '#e64532', 4.2)}
  </> : <>
    <SafehouseRail dusk={false} />
    <Clouds scene="dawn" />
    {glow(224, 56, 95, 65, '#ffd282', 6.8)}
    {water(504, 274, 103, 62)}
    {water(320, 249, 124, 53)}
    <Projection screen="morning" />
    <Launch dusk={false} />
    <Rooftop dusk={false} />
    <Terminal dusk={false} />
    {glow(335, 397, 58, 42, '#e38b22', 4.2)}
  </>
}

function Beanstalk() {
  const id = useId()
  return <>
    <Clouds scene="beanstalk" />
    {traffic('M373 7 C253 6 256 49 367 46', '#fff6c6', 6.2, 9)}
    {glow(437, 15, 70, 62, '#ffb445', 4.3)}
    <svg className={styles.skyCabin} viewBox="0 0 768 512" preserveAspectRatio="none">
      <defs>
        <image id={id + 'paint'} href={cityArt.beanstalk.painting} width="768" height="512" />
        <clipPath id={id + 'spine'}>
          <path d="M682 0H768V512H742Q643 263 682 0Z" />
        </clipPath>
        <clipPath id={id + 'wall'}>
          <path d="M87 344L105 369L115 371L128 389L167 433L184 436L186 444L201 461L218 463L232 480L235 493L254 512H87Z" />
        </clipPath>
        <clipPath id={id + 'car'}>
          <path d="M768 32Q654 69 636 111L619 142Q605 163 615 186Q597 254 597 316L595 323L603 365L624 419Q656 446 768 447Z" />
        </clipPath>
        <clipPath id={id + 'glass'}>
          <path d="M615 184Q638 145 768 101V263Q625 287 600 312Q599 245 615 184" />
        </clipPath>
        <linearGradient id={id + 'sun'}>
          <stop stopColor="#fff2cb" stopOpacity="0" />
          <stop offset=".53" stopColor="#fff2cb" stopOpacity=".32" />
          <stop offset=".57" stopColor="#fff2cb" stopOpacity=".09" />
          <stop offset="1" stopColor="#fff2cb" stopOpacity="0" />
        </linearGradient>
      </defs>
      <use href={'#' + id + 'paint'} clipPath={'url(#' + id + 'wall)'} />
      {/* The other side of the gantry supplies the metal behind the rails. */}
      <g clipPath={'url(#' + id + 'spine)'} fill="none">
        <use href={'#' + id + 'paint'} transform="translate(768 0) scale(-2.65 1)" />
        <path d="M682 0Q643 263 742 512" stroke="#ffb452" strokeWidth="5" />
        <path d="M692 0Q651 248 755 512" stroke="#2d1819" strokeWidth="6" strokeDasharray="36 3" />
        <path d="M707 0Q670 241 769 502" stroke="#150f19" strokeWidth="9" />
        <path d="M714 0Q686 228 774 458" stroke="#ffbe5a" strokeWidth="1.7" />
        <path d="M727 0Q700 196 779 433" stroke="#0d0f19" strokeWidth="14" strokeDasharray="19 4" opacity=".7" />
      </g>
      <g className={styles.observationLift}>
        <use href={'#' + id + 'paint'} clipPath={'url(#' + id + 'car)'} />
        <g clipPath={'url(#' + id + 'glass)'}>
          <path className={styles.cityGlint} d="M495 96H563L485 334H417Z" fill={'url(#' + id + 'sun)'} />
        </g>
      </g>
    </svg>
  </>
}

export function CityScene({ district, attempt, light }: { district: District | 'safehouse'; attempt: number; light?: string }) {
  const dusk = attempt % 2 === 0
  const Scene = { safehouse: Safehouse, river: River, underway: Underway, beanstalk: Beanstalk, floodplain: Floodplain }[district]
  const phase = dusk ? 'dusk' : 'dawn'
  const art = district === 'safehouse' || district === 'river' ? cityArt[`${district}-${phase}`] : cityArt[district]
  return <div className={styles.cityScene}>
    <SceneFrame src={art.painting} size={districtArt} stretch={district !== 'safehouse'}
      backlight={light && <div className={styles.cityLit} style={{ maskImage: light }} />}>
      <Scene dusk={dusk} />
    </SceneFrame>
  </div>
}
