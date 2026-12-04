import { useId } from 'react'
import { cityArt } from './sources.ts'
import * as styles from './safehouseRail.module.css'

// The pinpoints on the high viaduct are very far away. Follow them around
// the hairpin, behind the pier, while the lower train passes in front.
function HighLine() {
  const id = useId()
  return <>
    <clipPath id={id}>
      <path d="M210 193L260 159H546V380H420V316H400V380H297V233L188 199Z" />
    </clipPath>
    <g clipPath={'url(#' + id + ')'} fill="none">
      <path id={id + 'line'} pathLength="100" d="M184 191C358 219 522 260 528 305C533 325 439 349 314 365" />
      <g className={styles.express}>
        <use href={'#' + id + 'line'} stroke="#fc8768" strokeWidth="5" opacity=".4" strokeDasharray="12 100" />
        <use href={'#' + id + 'line'} stroke="#fff0b8" strokeWidth="2.5" strokeDasharray="1.8 .7 1.8 .7 1.8 .7 1.8 .7 2 100" />
      </g>
    </g>
  </>
}

// Both paintings include an express on the viaduct. Extend a sliver of the
// hillside down to the top of the rail, then replace the train with its
// painted cutout. All coordinates here are native 1536 × 1024 pixels.
export function SafehouseRail({ dusk }: { dusk: boolean }) {
  const id = useId()
  const ref = (part: string) => 'url(#' + id + part + ')'
  return <svg className={styles.rail} viewBox="0 0 1536 1024" preserveAspectRatio="none">
    <defs>
      <clipPath id={id + 'span'}>
        <path d={dusk ? 'M269 309L312 355L353 372L378 380L424 397L479 419H1111V281H269Z' :
          'M0 277L35 197H839V439H0Z'} />
      </clipPath>
      <image id={id} href={cityArt[dusk ? 'safehouse-dusk' : 'safehouse-dawn'].painting} width="1536" height="1024" />
      <clipPath id={id + 'deck'}>
        <path d={dusk ? 'M377 383L409 393L531 400L721 416L1100 454V315H377Z' :
          'M0 285L57 297L243 329Q500 374 811 393V220H23L0 278Z'} />
      </clipPath>
      <filter id={id + 'feather'} x="-10%" y="-70%" width="120%" height="240%">
        <feGaussianBlur stdDeviation="3" />
      </filter>
      <mask id={id + 'gap'} maskUnits="userSpaceOnUse" x="0" y="240" width="760" height="202">
        <path filter={ref('feather')} fill="white" d={dusk ? 'M524 382L727 398V435L523 414Z' :
          'M0 259L249 308V353L0 307Z'} />
      </mask>
      <clipPath id={id + 'body'}>
        <path d={dusk ? 'M530 400Q532 390 537 390L710 404Q720 405 722 416Z' :
          'M56 298Q60 281 74 282L225 312Q239 314 241 330Z'} />
      </clipPath>
      <linearGradient id={id + 'rail'}>
        <stop stopColor="#f3bda3" stopOpacity="0" />
        <stop offset=".17" stopColor="#f3bda3" />
        <stop offset=".82" stopColor="#e2a695" />
        <stop offset="1" stopColor="#eea698" stopOpacity="0" />
      </linearGradient>
      <radialGradient id={id + 'light'}>
        <stop stopColor="#fffdee" />
        <stop offset=".17" stopColor="#ffdc9a" stopOpacity=".8" />
        <stop offset="1" stopColor="#ff8d53" stopOpacity="0" />
      </radialGradient>
    </defs>
    {dusk && <HighLine />}
    <g clipPath={ref('deck')}>
      <g mask={ref('gap')}>
        <use href={'#' + id} x={dusk ? 0 : -24} y={dusk ? 21 : 29} />
      </g>
    </g>
    <path fill="none" stroke={dusk ? '#6d6680' : '#615f57'} strokeWidth="3"
      d={dusk ? 'M526 400L726 416.5' : 'M54 297.8L246 331'} />
    <path fill="none" stroke={ref('rail')} strokeWidth="1"
      d={dusk ? 'M503 397.4L746 416.9' : 'M39 294L266 333.2'} />
    <g clipPath={ref('span')}>
      <g className={dusk ? styles.depart : styles.arrive}>
        <g transform={dusk ? 'skewY(-4.76) translate(-530 -400)' : 'skewY(-9.82) translate(-56 -298)'}>
          <use href={'#' + id} clipPath={ref('body')} />
        </g>
        <g transform={dusk ? 'translate(187 -3)' : 'translate(6 -6) scale(-1 1)'}>
          <ellipse cx="21" cy="1" rx="35" ry="3" fill={ref('light')} opacity=".37" />
          <ellipse rx="22" ry="8" fill={ref('light')} />
          <path d="M-2 0H2" stroke="#fff7d9" strokeWidth="2.2" />
        </g>
        <path d={dusk ? 'M2 -4H7' : 'M181 -4H184'} stroke="#ff704f" strokeWidth="2.1" />
      </g>
    </g>
  </svg>
}
