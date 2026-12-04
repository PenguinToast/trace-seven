import { useId, type CSSProperties, type ReactNode } from 'react'
import { districtArt } from './painting.ts'
import { cityArt } from './sources.ts'
import * as styles from './harborAir.module.css'

function Feather({ id, width, overlap, x = 0, end = 0 }: {
  id: string; width: number; overlap: number; x?: number; end?: number
}) {
  return <>
    <linearGradient id={id + 'join'}>
      <stop stopColor="white" stopOpacity="0" />
      <stop offset={(overlap - end) / width} stopColor="white" />
      <stop offset={1 - end / width} stopColor="white" />
      {end > 0 && <stop offset="1" stopColor="white" stopOpacity="0" />}
    </linearGradient>
    <mask id={id} maskUnits="userSpaceOnUse" x={x} y="0" width={width} height="512">
      <rect x={x} width={width} height="512" fill={'url(#' + id + 'join)'} />
    </mask>
  </>
}

// Overlap the ends of a strip of sky. The next copy gradually takes over
// the trailing edge, so travelling one pitch gives exactly the first frame.
// The skyline matte stays put while the cloud tops billow behind it.
export type Bank = {
  art: string; strip: [number, number]; span: [number, number]; shape: string
  wind: number; softness: number
}

function cloudStrip(id: string, { art, strip, span, wind, softness, shape }: Bank) {
  const [x, width] = strip, [left, right] = span
  const pitch = Math.round(width * .78)
  const seconds = pitch / Math.abs(wind)
  const drift = {
    animationDuration: seconds + 's', animationDelay: -seconds * (wind < 0 ? .09 : .91) + 's',
    animationDirection: wind < 0 ? 'normal' : 'reverse',
  }
  const rise = { animationDuration: 5 + softness * .42 + 's' }
  const tiles = <>
    <defs>
      <Feather id={id + 'tile'} width={width} overlap={width - pitch} />
      <g id={id + 'strip'} mask={'url(#' + id + 'tile)'}>
        <use href={art} x={-x} />
      </g>
    </defs>
    {Array.from({ length: Math.ceil((right - left) / pitch) + 2 }, (_, i) =>
      <use key={i} href={'#' + id + 'strip'} x={left + (i - 1) * pitch} />)}
  </>
  const skyline = <>
    <filter id={id + 'fade'} x="-25%" y="-50%" width="150%" height="200%">
      <feGaussianBlur stdDeviation={softness} />
    </filter>
    <path d={shape} fill="white" filter={'url(#' + id + 'fade)'} />
  </>
  return { pitch, drift, rise, tiles, skyline }
}

// Translate the painted cloud strip inside a stationary, feathered skyline.
// A moving SVG group under a blur would rasterize the entire map on each frame.
export function CloudBank({ frame, height, children, ...bank }: Bank & {
  frame: typeof districtArt
  height: number
  children?: ReactNode
}) {
  const id = useId()
  const [left, right] = bank.span, width = right - left
  const { pitch, drift, rise, tiles, skyline } = cloudStrip(id, bank)
  const travel = width + pitch
  return <>
    <svg className={styles.definitions}>
      <mask id={id} maskContentUnits="objectBoundingBox">
        <g transform={`scale(${1 / width} ${1 / height}) translate(${-left} 0)`}>{skyline}</g>
      </mask>
    </svg>
    <div className={styles.bank} style={{ ...frame.box(left, 0, width, height), maskImage: 'url(#' + id + ')' }}>
      <div className={styles.cloudRise} style={rise}>
        <div className={styles.cloudWind} style={{
          ...drift, width: 100 * travel / width + '%', '--pitch': -100 * pitch / travel + '%',
        } as CSSProperties}>
          <svg viewBox={`${left} 0 ${travel} ${height}`} preserveAspectRatio="none">{tiles}</svg>
        </div>
      </div>
      {children}
    </div>
  </>
}

// On the Beanstalk the sky fills the map. Paint each long strip just once
// and translate its outer SVG, so a frame needn't rebuild every soft mask.
function HighClouds() {
  const id = useId(), art = '#' + id
  const pitch = 595, width = districtArt.width + pitch
  const bank = (y: number, height: number, seconds: number, feather?: string) =>
    <div className={styles.highCloud} style={{ ...districtArt.box(0, y, 768, height),
      maskImage: (feather ? feather + ', ' : '') + 'linear-gradient(90deg, transparent 16%, black 22%)' }}>
      <svg className={styles.cloudWind} preserveAspectRatio="none" viewBox={`0 ${y} ${width} ${height}`}
        style={{ '--pitch': -100 * pitch / width + '%', width: 100 * width / 768 + '%', height: '100%',
          animationDuration: seconds + 's', animationDelay: feather ? '-1.5s' : '-44s' } as CSSProperties}>
        {[-pitch, 0, pitch, 2 * pitch].map(x =>
          <use href={art + (feather ? 'sky' : 'crest')} key={x} x={x} />)}
      </svg>
    </div>
  return <>
    <svg className={styles.harborAir} viewBox="0 0 768 512" preserveAspectRatio="none">
      <defs>
        <image id={id} href={cityArt.beanstalk.empty} width="768" height="512" />
        <clipPath id={id + 'shaft'}><path d="M515 0H768V512H515Z" /></clipPath>
        <Feather id={id + 'east'} x={358} width={381} overlap={24} />
        <Feather id={id + 'tile'} width={739} overlap={739 - pitch} />
        <Feather id={id + 'near'} width={768} overlap={768 - pitch} end={72} />
        {/* Omit the cable and overlap 24 units of cloud either side of it. */}
        <g id={id + 'sky'} mask={'url(' + art + 'tile)'}>
          <svg width="382" height="512" viewBox="0 0 382 512" overflow="hidden"><use href={art} /></svg>
          <g mask={'url(' + art + 'east)'}>
            <svg x="358" width="381" height="512" viewBox="387 0 381 512" overflow="hidden"><use href={art} /></svg>
          </g>
        </g>
        <image id={id + 'crest'} href={cityArt.beanstalk.clouds} mask={'url(' + art + 'near)'}
          y="256" width="768" height="256" />
      </defs>
      <use href={art} clipPath={'url(' + art + 'shaft)'} />
    </svg>
    {bank(142, 224, 238, 'radial-gradient(ellipse 43% 50% at 43% 50%, black 72%, transparent)')}
    <svg className={styles.harborAir} viewBox="0 0 768 512" preserveAspectRatio="none">
      <clipPath id={id + 'line'}><path d="M382.8 112H386.5V278L385 311H384L382.8 278Z" /></clipPath>
      <use href={art} clipPath={'url(' + art + 'line)'} />
      <g className={styles.cityLift}>
        <path d="M382 96L384 92H385L387 96V104L385 107H384L382 104Z" fill="#412237" />
        <path d="M382 97H387M382 103H387" stroke="#ffb255" />
        <path d="M383 95H386M383 105H386" stroke="#fff2bb" />
      </g>
    </svg>
    {bank(211, 239, 106, 'radial-gradient(ellipse 62% 50% at 72% 50%, black 73%, transparent)')}
    {bank(256, 256, 58)}
  </>
}

export function Clouds({ scene }: { scene: 'dawn' | 'dusk' | 'beanstalk' }) {
  const id = useId(), art = '#' + id
  if (scene === 'beanstalk') return <HighClouds />
  return <div className={styles.harborAir}>
    <svg className={styles.definitions}><defs>
      {scene === 'dawn'
        ? <image id={id} href={cityArt['safehouse-dawn'].painting} width="768" height="512" />
        : <image id={id} href={cityArt['safehouse-dusk'].clouds} x="241" width="306" height="172" />}
    </defs></svg>
    {scene === 'dawn' && <>
      <CloudBank frame={districtArt} height={174} art={art} strip={[269, 210]} span={[242, 477]} wind={-2.1} softness={4}
        shape="M259 -12H468V51L380 62L281 55L259 56Z" />
      <CloudBank frame={districtArt} height={174} art={art} strip={[348, 131]} span={[326, 480]} wind={-3.4} softness={5}
        shape="M344 62Q392 65 438 47L470 54V119L333 124L354 94Z" />
    </>}
    {scene === 'dusk' && <>
      <CloudBank frame={districtArt} height={174} art={art} strip={[256, 273]} span={[326, 511]} wind={1.25} softness={3.5}
        shape="M346 27L380 -12H505L499 30Q441 16 379 37Z" />
      <CloudBank frame={districtArt} height={174} art={art} strip={[265, 232]} span={[278, 478]} wind={2.9} softness={5}
        shape="M296 94L341 76Q411 57 461 69L439 92L423 122L374 130L320 148Z" />
    </>}
  </div>
}

// Sample a sliver of open water directly beside each curl or frond to
// cover its resting position. Only the cutout pivots in the breeze.
function Tip({ art, d, clear, origin, water, frond }: {
  art: string; d: string; clear: string; origin: string; water: string; frond?: boolean
}) {
  const id = useId()
  return <>
    <clipPath id={id}><path d={d} /></clipPath>
    <mask id={id + 'gap'}>
      <path d={clear} stroke="white" strokeWidth="2.6" fill="white" filter={'url(' + art + 'edge)'} />
    </mask>
    <g mask={'url(#' + id + 'gap)'}><use href={art} transform={water} /></g>
    <g className={frond ? styles.harborFrond : styles.harborCurl} style={{ transformOrigin: origin }}>
      <use href={art} clipPath={'url(#' + id + ')'} />
    </g>
  </>
}

export function Rooftop({ dusk }: { dusk: boolean }) {
  const id = useId(), art = '#' + id
  return <svg className={styles.harborAir} viewBox="0 0 768 512" preserveAspectRatio="none">
    <defs>
      <image id={id} href={cityArt[dusk ? 'safehouse-dusk' : 'safehouse-dawn'].painting} width="768" height="512" />
      <filter id={id + 'edge'} x="-35%" y="-35%" width="170%" height="170%"><feGaussianBlur stdDeviation="1.2" /></filter>
      <filter id={id + 'rim'} x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="3" /></filter>
      <linearGradient id={id + 'steam'} x1="0" y1="1" x2="0" y2="0">
        <stop stopColor="#ffe8ca" stopOpacity=".53" />
        <stop offset="1" stopColor="#ffc6b6" stopOpacity="0" />
      </linearGradient>
      {/* The launch passes behind the reader, antenna dish and palm. */}
      <clipPath id={id + 'near'}>
        <path d={dusk
          ? 'M197 304H254L251 310L248 316L242 329L255 334L259 344H193Z M618 343Q631 310 661 300L692 340Z'
          : 'M251 288H290L297 298L293 315L286 319L282 328H250Z M477 327Q479 308 507 328Z M612 326Q635 298 675 294V326Z'} />
      </clipPath>
    </defs>
    <use href={art} clipPath={'url(#' + id + 'near)'} />
    <g transform={dusk ? 'translate(107 390)' : 'translate(164 418) scale(-1 1)'}
      fill="none" stroke={'url(#' + id + 'steam)'} strokeLinecap="round" filter={'url(#' + id + 'edge)'}>
      <path className={styles.steam} pathLength="100" strokeWidth="3" d="M0 0C3 -10 -10 -15 0 -24S17 -37 6 -45S9 -57 24 -68" />
      <path className={styles.steam} pathLength="100" strokeWidth="2" d="M-4 0C-6 -8 5 -17 1 -24S-6 -35 7 -41S13 -51 12 -58" />
    </g>
    {/* Drops collect at the low points of the wet awning, then break away. */}
    {dusk && [[96.5, 100], [171, 89], [201, 77], [263, 55], [344, 22]].map(([x, y], i) =>
      <g key={x} transform={`translate(${x} ${y})`}>
        <path className={styles.drip} fill="#ffe1c9" d="M0 0Q2.1 5 0 5Q-1.7 5 0 0"
          style={{ animationDelay: -i * 1.89 + 's', animationDuration: 3.5 + (i * 3 % 5) * 1.1 + 's' }} />
      </g>)}
    <Tip art={art} origin={dusk ? '254px 287px' : '296px 302px'} water="translate(-13 0)"
      clear={dusk ? 'M255 289Q265 288 264 304L260 314L252 322Q247 318 251 312L254 308Z' :
        'M296 305Q308 301 305 316L302 320Q301 328 293 337L290 330Q290 323 294 319Z'}
      d={dusk ? 'M252 286Q263 291 263 303L259 313L254 316L253 321Q249 318 251 313L253 304Z' :
        'M292 299Q306 304 304 313L300 315Q303 321 297 325Q300 330 293 336Q290 333 294 331Q297 329 293 327Q291 325 295 319Z'} />
    <Tip art={art} frond origin={dusk ? '565px 390px' : '634px 317px'}
      water={dusk ? 'translate(-3 385) scale(1 2) translate(0 -375)' : 'translate(0 313) scale(1 5) translate(0 -350)'}
      clear={dusk ? 'M560 382Q551 382 546 385L537 401L535 409Q542 401 550 398L559 396Z' :
        'M625 311Q610 318 601 338L609 335L611 351Q619 340 624 334L631 331Z'}
      d={dusk ? 'M565 383Q552 383 548 386L542 396L536.5 408Q542 399 548 398L557 395L565 396Z' :
        'M631 309Q611 320 602 339L613 332L611.5 349Q619 340 624 333L636 330Z'} />
    <path className={styles.harborLight} fill="none" stroke={dusk ? '#ff8459' : '#ffc166'} strokeWidth="6"
      filter={'url(#' + id + 'rim)'} d={dusk
        ? 'M230 332Q253 332 261 364M253 377Q251 392 264 400'
        : 'M277 365Q299 374 307 394L301 404M284 344Q300 350 297 370'} />
  </svg>
}
