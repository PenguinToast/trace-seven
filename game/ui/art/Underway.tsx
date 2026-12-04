import { useId } from 'react'
import { cityArt } from './sources.ts'
import { box, glow, water } from './cityArt.tsx'
import * as styles from './underway.module.css'
import * as city from './cityScene.module.css'

// Slots under the handrail let the carriages pass behind the original
// paint, including each post and the narrow strip of reflected sunlight.
const posts = [
  [157, 143], [162.5, 142.5], [175.5, 141.5], [189, 141], [202.5, 140], [217, 139],
  [232, 138], [246.5, 137], [260, 136], [272.5, 135.5], [289.5, 134], [308, 133],
  [326, 131.5], [344, 130.5], [362, 129], [379, 127], [397.5, 125.5], [416, 123.5],
  [435, 121], [452.5, 119], [471.5, 116.5], [488.5, 114.5], [504.5, 111.5], [516, 109.5],
  [533.5, 107], [551, 103.5], [569.5, 100], [587.5, 96.5], [604.5, 92.5], [622, 88],
  [635.5, 85],
]
const handrail = posts.slice().reverse().map(([x, y]) => 'L' + x + ' ' + (y - .25)).join('')
const gaps = posts.slice(1).map(([x, y], i) => {
  const [left, top] = posts[i]
  return `M${left + .75} ${top + 2}L${x - .75} ${y + 2}v5.8L${left + .75} ${top + 7.8}Z`
}).join('')

// The cars were painted in perspective. Unskew three different cuts into
// the same 100-unit carriage so each can take its turn rounding the bend.
const consist = ['cab', 'car', 'rear', 'car', 'rear', 'car', 'cab']
const departure = (i: number) => ({ animationDelay: i - 4.2 + 's' })

function Metro() {
  const key = useId()
  const ref = (name: string) => 'url(#' + key + name + ')'
  const art = '#' + key + 'paint'
  const empty = '#' + key + 'empty'
  return <svg className={styles.underwayRail} viewBox="0 0 768 512" preserveAspectRatio="none">
    <defs>
      <image id={key + 'paint'} href={cityArt.underway.painting} width="768" height="512" />
      <image id={key + 'empty'} href={cityArt.underway.empty} width="768" height="512" />
      <linearGradient id={key + 'blend'} gradientUnits="userSpaceOnUse" x1="0" y1="98" x2="15" y2="219">
        <stop stopColor="white" stopOpacity="0" />
        <stop offset=".23" stopColor="white" />
        <stop offset=".79" stopColor="white" />
        <stop offset="1" stopColor="white" stopOpacity="0" />
      </linearGradient>
      <mask id={key + 'strip'}>
        <path d="M0 0H651L632 100L581 223H0Z" fill={ref('blend')} />
      </mask>
      <clipPath id={key + 'bridge'}>
        <path d={'M155 143L158 146Q158 140 151 135L159 138L151 123L159 125L151 104L156 89L147 81L143 62L201 61L234 80L301 90L451 73L552 44L647 41' + handrail + 'Z'} />
        <path d={gaps} />
      </clipPath>
      <clipPath id={key + 'vines'}>
        <path d="M559 53L563 59L562 66L563 66L561 73L562 75L563 70L567 65L568 72L566 76L568 76L569 94L571 99L570 92L572 91L570 87L569 80L573 84L572 80L569 77L570 72L573 74L570 66L576 69L575 64L570 61L571 53Z
          M595 58L596 77L597 77L597 58Z
          M633 56L634 69L631 73L633 76L634 73L632 80L631 85L636 82L641 61Z" />
      </clipPath>
      <clipPath id={key + 'cabCut'}>
        <path d="M481 95L560 74Q585 68 597 80Q603 85 604 96L481 121Z" />
      </clipPath>
      <clipPath id={key + 'door'}>
        <path d="M547 77L559 75V104L547 106Z" />
      </clipPath>
      <clipPath id={key + 'carCut'}>
        <path d="M309 119.5L414 105.5V131L309 142Z" />
      </clipPath>
      <clipPath id={key + 'rearCut'}>
        <path d="M234 127.5L309 119.4V142L234 148Z" />
      </clipPath>
      <linearGradient id={key + 'skirt'} x2="0" y2="1">
        <stop stopColor="#947221" />
        <stop offset=".5" stopColor="#a38326" />
        <stop offset=".55" stopColor="#514826" />
        <stop offset="1" stopColor="#1c2c26" />
      </linearGradient>
      <g id={key + 'cab'}>
        <g transform="matrix(.813 .2138 0 1 -391.057 -223.348)">
          <use href={art} clipPath={ref('cabCut')} />
          {/* The painted vine crosses the door. Keep it rooted to the bridge. */}
          <use href={art} clipPath={ref('door')} transform="translate(15 -2.4)" />
        </g>
      </g>
      <g id={key + 'car'} transform="matrix(.9524 .1254 0 1.145 -294.286 -201.34)">
        <use href={art} clipPath={ref('carCut')} />
      </g>
      <g id={key + 'rear'} transform="matrix(1.3333 .1083 0 1.25 -312 -210.975)">
        <use href={art} clipPath={ref('rearCut')} />
      </g>
      <clipPath id={key + 'windows'}>
        <path d="M4 -21H95V-7H4Z" />
      </clipPath>
      <clipPath id={key + 'windshield'}>
        <path d="M0 320L21 410H0Z M10 323L107 353Q124 359 132 407L32 411Z M171 376L187 380L189 405L174 407Z M191 382L202 386L205 403L192 405Z" />
      </clipPath>
      <linearGradient id={key + 'glass'} gradientTransform="rotate(15)">
        <stop stopColor="#f3ffdf" stopOpacity="0" />
        <stop offset=".45" stopColor="#fff6c5" stopOpacity=".37" />
        <stop offset=".51" stopColor="#fff6c5" stopOpacity=".07" />
        <stop offset=".62" stopColor="#fff6c5" stopOpacity=".22" />
        <stop offset="1" stopColor="#ffd79a" stopOpacity="0" />
      </linearGradient>
      <linearGradient id={key + 'headlight'}>
        <stop stopColor="#fff4af" stopOpacity=".85" />
        <stop offset=".35" stopColor="#ffc052" stopOpacity=".25" />
        <stop offset="1" stopColor="#ffb02d" stopOpacity="0" />
      </linearGradient>
      <radialGradient id={key + 'tail'}>
        <stop stopColor="#ff5a1e" stopOpacity=".97" />
        <stop offset="1" stopColor="#eb2b16" stopOpacity="0" />
      </radialGradient>
      <radialGradient id={key + 'beam'}>
        <stop stopColor="#fffacd" stopOpacity=".93" />
        <stop offset=".28" stopColor="#ffa51b" stopOpacity=".55" />
        <stop offset="1" stopColor="#ff9121" stopOpacity="0" />
      </radialGradient>
    </defs>
    <use href={empty} mask={ref('strip')} />
    <g clipPath={ref('bridge')}>
      {consist.map((part, i) => {
        const start = departure(i)
        return <g className={styles.underwayCoach} style={start} key={i}>
          <g id={key + 'coach' + i} transform={i === 6 ? 'translate(100) scale(-1 1)' : undefined}>
            <path d="M-.5 -24H83L99 -9V10H-.5Z" fill={ref('skirt')} />
            <use href={'#' + key + part} />
            <path d="M0 -25V9" stroke="#1c251d" strokeWidth="2.8" />
            <path d="M2 1H97" stroke="#ead286" strokeWidth=".7" />
            {i === 0 && <>
              <path d="M94 -7L163 -17L171 0L95 -3Z" fill={ref('headlight')} />
              <ellipse cx="96" cy="-5" rx="24" ry="13" fill={ref('beam')} />
              <ellipse cx="122" cy="2" rx="36" ry="2" fill={ref('beam')} />
              <path d="M86 -7H90V-4H86Z M96 -6H99V-4H96Z" fill="#fffbd3" />
            </>}
            {i === 6 && <>
              <path d="M82 -10L99 -6V-1L83 -4Z" fill="#8b351e" />
              <ellipse cx="92" cy="-5" rx="17" ry="12" fill={ref('tail')} />
              <path d="M86 -7L90 -6M94 -5L97 -4" stroke="#ffbaa0" strokeWidth="2" />
            </>}
          </g>
          <g clipPath={ref('windows')}>
            <path className={styles.windowSun} style={start} fill={ref('glass')} d="M-8 -25H28L15 0H-21Z" />
          </g>
        </g>
      })}
      <use href={empty} clipPath={ref('vines')} />
    </g>
    {/* The red car is stopped at the platform. The same express crosses
        its curved glass in reverse, behind the bars of the window. */}
    <g clipPath={ref('windshield')} className={styles.commuterGlass}>
      <g transform="matrix(-.43 -.028 0 .72 266 306)" opacity=".23">
        {consist.map((_, i) => <g className={styles.underwayCoach} style={departure(i)} key={i}>
          <use href={'#' + key + 'coach' + i} />
        </g>)}
      </g>
      <path className={styles.stationLight} d="M0 299H69L25 430H-44Z" fill={ref('glass')} />
    </g>
    <path className={styles.doorLight} pathLength="100" fill="none" stroke="#fff6b8" strokeWidth="5"
      d="M206 404L173 410L167 423L0 466" />
  </svg>
}

// The wall, projection grid and fish are all painted on one plane. Keep
// that plane still. Only the light inside the scales and fin rays moves.
function Koi() {
  const id = useId()
  return <svg style={box(570, 0, 198, 232)}
    viewBox="0 0 396 464" preserveAspectRatio="none">
    <defs>
      <clipPath id={id + 'outline'}>
        <path d="M92 410Q95 403 96 397Q91 391 101 372Q100 353 112 341Q136 307 178 280
          Q218 248 252 229Q263 218 266 189Q269 169 284 148L283 115Q225 114 188 185
          Q195 134 226 96Q253 59 315 0H396V31L315 69Q304 88 309 107
          Q350 130 359 179Q364 224 350 265L341 289Q350 284 365 267Q380 250 396 243
          V299Q384 309 364 302Q344 295 329 303Q298 341 235 371Q248 375 304 355
          Q323 350 333 357Q344 372 362 402Q348 400 324 405Q292 410 259 394
          Q232 381 219 384Q172 410 130 418Q105 420 92 410Z" />
      </clipPath>
      <radialGradient id={id + 'shine'}>
        <stop stopColor="#faffbe" stopOpacity=".68" />
        <stop offset=".48" stopColor="#ebff87" stopOpacity=".32" />
        <stop offset="1" stopColor="#ddff76" stopOpacity="0" />
      </radialGradient>
    </defs>
    <g clipPath={'url(#' + id + 'outline)'}>
      <ellipse className={styles.koiGleam} rx="73" ry="91" fill={'url(#' + id + 'shine)'} />
      <path className={styles.koiFin} d="M219 380Q306 376 341 370M221 382Q306 398 353 388M224 384Q309 411 365 400" />
      <path className={styles.koiTail} d="M291 123Q277 60 331 -10M285 117Q254 91 201 148M288 118Q249 109 186 185" />
      <circle className={city.koiEye} cx="165" cy="364" r="3.4" fill="#fffde1" />
    </g>
  </svg>
}

export function Underway() {
  return <>
    <Metro />
    <div className={styles.underwayShaft} style={box(169, 0, 95, 247)} />
    <div className={styles.underwayShaft} style={box(484, 0, 128, 308)} />
    <Koi />
    {glow(386, 51, 60, 39, '#ffd86e', 5.4)}
    <div className={styles.underwayVapor} style={box(681, 283, 30, 34)} />
    <div className={styles.underwayVapor} data-wisp="" style={box(680, 285, 28, 33)} />
    {water(685, 441, 83, 70)}
  </>
}
