import { useId } from 'react'
import { Projection } from './Projection.tsx'
import { Wake } from './Wake.tsx'
import { River } from './River.tsx'
import { Floodplain } from './Floodplain.tsx'
import { Underway } from './Underway.tsx'
import { glow, box, traffic, water } from './cityArt.tsx'
import { Clouds, Rooftop } from './HarborAir.tsx'
import type { District } from '../../heist/routes.ts'
import './cityScene.css'

// The crossing sits behind the reader, between the roof and the far shore.
function Launch({ dusk }: { dusk: boolean }) {
  const hull = useId()
  return <div className="cityCrossing" style={box(dusk ? 199 : 260, dusk ? 302 : 285, dusk ? 450 : 373, 36)}>
    <svg viewBox="0 0 400 36" preserveAspectRatio="none">
      <clipPath id={hull}>
        <path d="M25 66L44 66V58H55V60L63 59V50L72 49V45H77V48L87 47L96 50L90 54V66H103L105 61H117L120 65L136 69L133 77L33 76Z" />
      </clipPath>
      <Wake boat="harbor" className="harborPass">
        <path d="M3 21H40L35 23H8ZM11 24H30V25H13Z" fill="#302238" opacity=".39" />
        <g transform="scale(.36 .42) translate(-22 -27)">
          <image clipPath={'url(#' + hull + ')'} x="-954" y="-464" width="1536" height="1024"
            href="/heist-art/safehouse-dawn.webp" style={{ filter: dusk ? 'brightness(.56) hue-rotate(-37deg)' : 'brightness(.8)' }} />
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
  return <svg className="cityTerminal" viewBox="0 0 768 512" preserveAspectRatio="none">
    <clipPath id={id}>
      <path d={dusk ? 'M277 362L327 367L313 398L263 394Z' : 'M326 378L361 378L345 410L311 410Z'} />
    </clipPath>
    <path className="cityLink" pathLength="100" fill="none" stroke="#ffe49a" strokeWidth=".95"
      d={dusk ? 'M294 431Q338 439 327 402' : 'M258 324Q234 360 279 371Q299 377 307 403'} />
    <g clipPath={'url(#' + id + ')'}>
      <g transform={dusk ? 'matrix(.96 .08 -.45 1 277 361)' : 'matrix(.8 0 -.47 1 326 377)'}>
        <g className="cityGlassSweep" fill={dusk ? '#ff9893' : '#ffd178'}>
          <rect width="58" height="16" opacity=".15" />
          <path d="M0 16H55V17H0Z" opacity=".63" />
        </g>
        <path className="cityKeystroke" stroke="#ffdb94" strokeWidth="1.3" d="M3 5H18M3 8H30M3 11H10M3 14H18" />
      </g>
    </g>
  </svg>
}

function Safehouse({ dusk }: { dusk: boolean }) {
  return dusk ? <>
    <Clouds scene="dusk" />
    {traffic('M102 97 Q380 140 183 181', '#ffcb9d', 8, 7)}
    {glow(582, 114, 96, 205, '#ff664f', 4.8)}
    {water(480, 283, 137, 91)}
    {water(289, 278, 62, 62)}
    <Projection screen="evening" />
    <Launch dusk />
    <Rooftop dusk />
    <Terminal dusk />
    {glow(294, 387, 79, 58, '#e64532', 4.2)}
    <div className="citySteam" style={box(91, 325, 33, 67)} />
  </> : <>
    <Clouds scene="dawn" />
    {traffic('M119 164 Q285 185 385 194', '#ffe2ae', 8.7, 11)}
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
    <div className="cityLift" style={box(384.6, 88, 0, 224)}><i /></div>
    <svg className="skyCabin" viewBox="0 0 768 512" preserveAspectRatio="none">
      <defs>
        <linearGradient id={id + 'fade'}>
          <stop offset=".6" stopColor="white" stopOpacity="0" />
          <stop offset=".77" stopColor="white" />
        </linearGradient>
        <mask id={id + 'sky'}><rect width="768" height="512" fill={'url(#' + id + 'fade)'} /></mask>
        <clipPath id={id + 'car'}>
          <path d="M691 0L674 68Q628 100 611 168L615 186Q595 255 596 324L604 360L624 418Q633 438 716 445L741 512H768V0Z" />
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
      <image href="/heist-art/beanstalk-empty.webp" width="768" height="512" mask={'url(#' + id + 'sky)'} />
      <g className="observationLift">
        <g clipPath={'url(#' + id + 'car)'}>
          <image href="/heist-art/beanstalk.webp" width="768" height="512" />
        </g>
        <g clipPath={'url(#' + id + 'glass)'}>
          <path className="cityGlint" d="M495 96H563L485 334H417Z" fill={'url(#' + id + 'sun)'} />
        </g>
      </g>
    </svg>
  </>
}

// WebKit may deliver SVG image load events before React attaches the
// handler. Decode the same cached URLs before uncovering the animated copy.
function stage(node: HTMLDivElement | null) {
  if (!node) return
  const paintings = Array.from(node.querySelectorAll('image'))
  if (!paintings.length) return
  node.style.visibility = 'hidden'
  Promise.all(paintings.map(element => {
    const image = new Image()
    image.src = element.href.baseVal
    return image.decode()
  })).then(() => { node.style.visibility = '' }, () => {
    // A missing plate must leave the original still painting intact.
    node.hidden = true
  })
}

export function CityScene({ district, attempt }: { district: District | 'safehouse', attempt: number }) {
  const dusk = attempt % 2 === 0
  const Scene = { safehouse: Safehouse, river: River, underway: Underway, beanstalk: Beanstalk, floodplain: Floodplain }[district]
  return <div className="cityScene" aria-hidden="true"><div className="cityStage" key={district + dusk} ref={stage}><Scene dusk={dusk} /></div></div>
}
