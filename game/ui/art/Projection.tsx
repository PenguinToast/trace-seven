import { useId } from 'react'
import { cityArt } from './sources.ts'
import { LightTrail } from './LightTrail.tsx'
import * as styles from './projection.module.css'

// Trace the rightmost 568 pixels of each painting. The display refresh
// and the current in its seams stay inside the glass, independent of eyes.
const screens = {
  ice: {
    glass: 'M-24 0H568V441Q425 493 304 655Q282 691 257 658L239 596Q185 559 194 528Q154 523 151 466Q92 460 69 431L107 252Q-15 151 -24 0Z',
    seams: ['M556 104L510 114 482 137 463 146 438 148 414 173 390 193 396 226 397 280 381 306 361 326 351 363 369 378 391 403 423 420 415 445 396 470'],
    color: '#bcffff',
  },
  morning: {
    glass: 'M188 237V112L211 75Q236 32 279 36Q314 40 333 112L340 131L354 148Q363 160 338 171L344 191L342 211L335 226Q343 277 313 277L288 255Z',
    seams: ['M182 239Q195 204 222 182L251 168V210Q287 146 253 140Q237 133 211 133L211 75'],
    color: '#bee8ff',
  },
  evening: {
    glass: 'M98 332L101 250Q106 159 163 115C217 71 268 112 280 178L257 194L248 304L177 363L167 411L149 373Q92 367 98 332',
    seams: ['M186 321Q191 252 208 230L279 179Q266 72 186 100Q114 134 103 231'],
    color: '#ffcf95',
  },
  day: {
    glass: 'M483 0H568V518L424 520Q394 507 414 452L401 435Q401 423 407 414Q388 390 412 367L408 350Q380 329 396 310L442 251L434 202Z',
    seams: ['M426 489Q466 447 500 433L568 407', 'M471 335Q498 283 568 256'],
    color: '#abfdff',
  },
  night: {
    glass: 'M562 0H568V458L416 537Q392 529 412 482L406 456Q401 433 414 423L420 405Q391 392 403 376L443 326L439 277Z',
    seams: ['M412 534Q505 504 568 458', 'M454 444Q501 362 568 319'],
    color: '#ffcb95',
  },
  dam: {
    glass: 'M163 57L194 52Q199 33 253 8Q331 -14 391 21L383 72L402 93L416 145L410 179L418 218L367 239L192 208L184 167Q175 155 144 135Q134 127 151 106L156 87L165 81Z',
    seams: ['M218 212L244 175L289 134', 'M142 125L224 138L236 104L270 97L298 67L281 32Q312 79 411 128'],
    color: '#a9fff1',
  },
}

// Flatten the lower lid's angle first. The original painted eye can now
// close onto that line while the glass seams stay fixed in the facade.
function Blink({ night }: { night: boolean }) {
  const id = useId()
  const [x, y] = night ? [471, 322] : [476, 242]
  const socket = night ? 'M-8 1L-9 -40Q16 -47 46 -26L91 -9L87 5Q53 2 -8 4Z'
    : 'M-9 2L-10 -40Q7 -67 49 -39L96 -13L92 4Q39 2 -9 4Z'
  return <g transform={`translate(${x} ${y}) skewY(-32)`}>
    <defs>
      <linearGradient id={id} x1="0" y1=".9" x2="1" y2=".08">
        <stop stopColor={night ? '#ff9874' : '#eaced2'} />
        <stop offset=".39" stopColor={night ? '#e96460' : '#a988a7'} />
        <stop offset=".81" stopColor={night ? '#932d49' : '#694c80'} />
        <stop offset="1" stopColor={night ? '#71294d' : '#5b4171'} />
      </linearGradient>
      <filter id={id + 'blur'}><feGaussianBlur stdDeviation="2.6" /></filter>
      <mask id={id + 'edge'} maskUnits="userSpaceOnUse" x="-16" y="-65" width="122" height="78">
        <path d={socket} fill="white" filter={'url(#' + id + 'blur)'} />
      </mask>
    </defs>
    <g className={styles.portraitBlink} mask={'url(#' + id + 'edge)'}>
      <rect x="-12" y="-65" width="116" height="74" fill={'url(#' + id + ')'} />
      <path d="M15 -46L6 5M39 -40L31 5M58 -32L51 5M78 -28L72 4" stroke="#4a273b" opacity=".26" />
      <g className={styles.portraitLash} mask={'url(#' + id + 'edge)'}>
        <image href={cityArt[night ? 'river-dusk' : 'river-dawn'].painting}
          x="-968" width="1536" height="1024" transform={`skewY(32) translate(${-x} ${-y})`} />
      </g>
      <path className={styles.portraitRim} fill={night ? '#492440' : '#40314d'}
        d="M-9 -2Q11 1 33 -4C48 -7 66 -9 87 -7Q71 -6 59 -2C33 5 17 6 -9 -2Z" />
    </g>
  </g>
}

// The android over the dam wakes briefly, then goes back to sleep.
function Watcher() {
  const id = useId()
  return <>
    <circle className={styles.portraitSignal} cx="292" cy="122" r="15" fill="none" stroke="currentColor" strokeWidth="2" />
    <g transform="translate(212 60) skewY(6) scale(1 .82)">
      <clipPath id={id}><path d="M0 0Q11 -25 42 -1Q14 7 0 0" /></clipPath>
      <g className={styles.portraitWake}>
        <g clipPath={'url(#' + id + ')'}>
          <path fill="#74bfc3" d="M0 -25H42V6H0Z" />
          <g className={styles.portraitLook}>
            <circle cx="13" cy="-5" r="9" fill="#083c4d" />
            <circle cx="13" cy="-5" r="6.8" fill="#146273" stroke="#6fd1d2" strokeWidth=".9" />
            <circle cx="13" cy="-5" r="4.2" fill="#092d3c" />
            <circle cx="10" cy="-6" r="2" fill="#d1ffff" />
          </g>
        </g>
        <path d="M-4 0Q13 -24 43 -1Q15 -15 0 2Z" fill="#144855" />
      </g>
    </g>
  </>
}

// The harbour ads are much farther away. Keep the eyes behind the same
// atmospheric haze as the rest of each projection.
function Glance({ evening }: { evening: boolean }) {
  const eye = useId()
  const transform = evening ? 'translate(156 201) skewY(-21)' : 'translate(301 112) scale(-.91 1) skewY(-23)'
  return <g transform={transform} opacity={evening ? .5 : .35} style={{ filter: 'blur(.85px)' }}>
    <defs>
      <clipPath id={eye}><path d="M1 1Q12 -19 51 -1Q19 7 1 1Z" /></clipPath>
      <linearGradient id={eye + 'glass'} x2="0" y2="1">
        <stop stopColor={evening ? '#b54d60' : '#514f61'} />
        <stop offset="1" stopColor={evening ? '#ffb18a' : '#d0d3da'} />
      </linearGradient>
    </defs>
    <g className={styles.portraitWake}>
      <g clipPath={'url(#' + eye + ')'}>
        <path fill={'url(#' + eye + 'glass)'} d="M0 -11H53V5H0Z" />
        <g className={styles.portraitLook}>
          <circle cx="16" cy="-3" r="9" fill={evening ? '#82324e' : '#302f3d'} />
          <circle cx="16" cy="-3" r="5" fill="#271f36" />
          <circle cx="13" cy="-4" r="2.6" fill="#fff4cb" />
        </g>
      </g>
      <path d="M0 2Q10 -22 40 -9Q52 -5 61 -6C52 2 45 -3 33 -6Q15 -12 0 2Z" fill={evening ? '#762d44' : '#302f3d'} />
    </g>
  </g>
}

export function Projection({ screen }: { screen: keyof typeof screens }) {
  const id = useId()
  const { glass, color, seams } = screens[screen]
  const width = screen === 'ice' ? 1672 : 1536
  const height = screen === 'ice' ? 940 : 1024
  const left = width - 568
  return <div className={styles.cityProjection} data-screen={screen} style={{ color }}>
    <svg viewBox={`${-left} 0 ${width} ${height}`} preserveAspectRatio="none" width="100%" height="100%">
      <clipPath id={id} clipPathUnits="objectBoundingBox">
        <path d={glass} transform={`scale(${1 / width} ${1 / height}) translate(${left} 0)`} />
      </clipPath>
      {(screen === 'day' || screen === 'night') && <Blink night={screen === 'night'} />}
      {screen === 'dam' && <Watcher />}
      {(screen === 'morning' || screen === 'evening') && <Glance evening={screen === 'evening'} />}
    </svg>
    <div className={styles.glass} style={{ clipPath: 'url(#' + id + ')' }}>
      <div className={styles.portraitRefresh} style={{ width: 100 * 520 / width + '%', height: 100 * 225 / height + '%' }}>
        <svg viewBox="0 0 520 225" preserveAspectRatio="none" width="100%" height="100%">
          <linearGradient id={id + 'light'} x1="0" x2="0" y1="0" y2="1">
            <stop stopColor="currentColor" stopOpacity="0" />
            <stop offset=".72" stopColor="currentColor" stopOpacity=".18" />
            <stop offset=".76" stopColor="currentColor" stopOpacity=".055" />
            <stop offset="1" stopColor="currentColor" stopOpacity="0" />
          </linearGradient>
          <rect width="520" height="225" fill={'url(#' + id + 'light)'} />
          <path d="M0 165H520M0 162H520M0 144H520" stroke="currentColor" strokeWidth="1.5" opacity=".32" />
        </svg>
      </div>
      <svg viewBox={`${-left} 0 ${width} ${height}`} preserveAspectRatio="none" width="100%" height="100%">
        <LightTrail className={styles.portraitSeam} sections={12}>
          {seams.map(d => <path key={d} d={d} stroke="currentColor" strokeWidth="2" pathLength="100" />)}
        </LightTrail>
      </svg>
    </div>
  </div>
}
