import { useId } from 'react'
import { cityArt } from './sources.ts'
import * as styles from './harborAir.module.css'

const sky = {
  dawn: 'M277 -20H461V89Q444 115 369 104L343 57L278 48Z',
  dusk: 'M332 69Q355 65 390 91L427 94L416 114Q380 109 332 128Z',
  beanstalk: 'M138 228Q209 164 263 167L354 181L359 287Q262 338 144 320Z',
}

// Keep the masks fixed, with space for the clouds to drift on either
// side of the climber, the elevator cable and the city skyline.
export function Clouds({ scene }: { scene: keyof typeof sky }) {
  const id = useId()
  const art = scene === 'beanstalk' ? cityArt.beanstalk : cityArt[`safehouse-${scene}`]
  const bank = (d: string, depth: 'far' | 'near') => <>
    <mask id={id + depth}>
      <path d={d} fill="white" filter={'url(#' + id + 'feather)'} />
    </mask>
    <g mask={'url(#' + id + depth + ')'}>
      <use href={'#' + id} className={depth === 'far' ? styles.farDrift : styles.nearDrift} />
    </g>
  </>
  return <svg className={styles.harborAir} viewBox="0 0 768 512" preserveAspectRatio="none">
    <defs>
      <image id={id} href={art.painting} width="768" height="512" />
      <filter id={id + 'feather'} x="-30%" y="-50%" width="160%" height="200%">
        <feGaussianBlur stdDeviation={scene === 'beanstalk' ? 8 : 5} />
      </filter>
    </defs>
    {bank(sky[scene], 'far')}
    {scene === 'beanstalk' && bank('M192 349Q289 309 389 347L526 308L540 473L283 508L234 411Z', 'near')}
  </svg>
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
      {/* The launch passes behind the reader, antenna dish and palm. */}
      <clipPath id={id + 'near'}>
        <path d={dusk
          ? 'M197 304H254L251 310L248 316L242 329L255 334L259 344H193Z M618 343Q631 310 661 300L692 340Z'
          : 'M251 288H290L297 298L293 315L286 319L282 328H250Z M477 327Q479 308 507 328Z M612 326Q635 298 675 294V326Z'} />
      </clipPath>
    </defs>
    <use href={art} clipPath={'url(#' + id + 'near)'} />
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
