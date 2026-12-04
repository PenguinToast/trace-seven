import { useId } from 'react'
import { patch } from './atmosphere.tsx'
import { painting } from './painting.ts'
import { behind, sceneArt } from './sources.ts'
import * as styles from './storyProps.module.css'

// The pivot is the hook between Luz's fingers. The counterweight lags the
// red bead by a few frames, and sunlight catches the glass as it turns.
export function Earring() {
  const id = useId()
  const ref = (part: string) => 'url(#' + id + part + ')'
  // Keep clip paths in the SVG that draws each cutout. WebKit can lose
  // a clip referenced across two separately transformed SVGs.
  const jewel = <image href={sceneArt('beads')} x="-740" y="-200" width="1672" height="940" />
  return <div className={styles.earring} style={patch(370, 100, 184, 184)}>
    <svg viewBox="0 0 368 368">
      <defs>
        <filter id={id + 'soft'} x="-50%" y="-20%" width="200%" height="140%"><feGaussianBlur stdDeviation="4" /></filter>
        <mask id={id + 'patch'} maskUnits="userSpaceOnUse" x="128" y="60" width="120" height="250">
          <path d="M180 74H200V122L220 176V289H141V196L158 124 173 112Z" fill="white" filter={ref('soft')} />
        </mask>
      </defs>
      <image href={behind.shoulder} width="368" height="368" mask={ref('patch')} />
    </svg>
    <div className={styles.hook}>
      <svg viewBox="0 0 368 368">
        <clipPath id={id + 'hook'}>
          <path d="M182 67Q196 68 188 102L192 118 188 129Q211 152 190 166L194 179 175 190
            171 166Q153 140 176 129L174 108 182 100Q187 79 182 67Z" />
        </clipPath>
        <g clipPath={ref('hook')}>{jewel}</g>
      </svg>
      <div className={styles.drop}>
        <svg viewBox="0 0 368 368">
          <clipPath id={id + 'drop'}>
            <path d="M171 181L194 174 191 195Q230 249 202 266L191 270Q187 290 175 275
              L172 267Q143 255 160 215L176 191Z" />
          </clipPath>
          <g clipPath={ref('drop')}>{jewel}</g>
          <path className={styles.facet} stroke="#effffc" strokeWidth="3" fill="none" strokeLinecap="round"
            d="M182 206Q165 233 173 247" />
        </svg>
      </div>
    </div>
  </div>
}

const street = painting(576, 360)

// The bus, its two collectors and the light they cast on the road all
// approach along lines that meet at the same point down the avenue.
export function Trolley() {
  const id = useId()
  const ref = (name: string) => 'url(#' + id + name + ')'
  return <div className={styles.avenue} style={patch(548, 180, 288, 180)}>
    <svg viewBox={street.viewBox}>
      <defs>
        <clipPath id={id + 'lane'} clipPathUnits="objectBoundingBox">
          <path transform={`scale(${1 / street.width} ${1 / street.height})`} d="M-2 -240H580V366H29V220L-2 168Z" />
        </clipPath>
        <filter id={id + 'soft'}><feGaussianBlur stdDeviation="8" /></filter>
        <mask id={id + 'road'} maskUnits="userSpaceOnUse" x="0" y="0" width="576" height="360">
          <path fill="white" filter={ref('soft')} d="M34 167L149 66 249 7 323 0 398 100 419 246 389 361H164L61 256Z" />
        </mask>
        <radialGradient id={id + 'beam'}>
          <stop stopColor="#fffbd3" /><stop offset=".3" stopColor="#ffbc53" stopOpacity=".75" />
          <stop offset="1" stopColor="#ff851a" stopOpacity="0" />
        </radialGradient>
        <g id={id + 'reflection'}>
          <ellipse rx="21" ry="74" fill={ref('beam')} opacity=".48" />
          <path stroke="#ffec9d" strokeWidth="6" opacity=".7" strokeDasharray="1 5 2 7 3 4" d="M0 -55V53" />
        </g>
      </defs>
      <image href={behind.street} width="576" height="360" mask={ref('road')} />
    </svg>
    <div className={styles.lane} style={{ clipPath: ref('lane') }}>
      <div className={styles.arrival}>
        <svg viewBox={street.viewBox}>
          <ellipse cx="254" cy="219" rx="142" ry="8" fill="#131e29" opacity=".6" transform="rotate(4 254 219)" />
          <use href={'#' + id + 'reflection'} x="306" y="288" />
          <use href={'#' + id + 'reflection'} x="365" y="290" />
        </svg>
        <div className={styles.suspension}>
          <svg viewBox={street.viewBox}>
            <path d="M179 117L266 23M209 115L301 32" stroke="#20232b" strokeWidth="4" />
            <path d="M177 116L264 21M207 114L299 30" stroke="#ffca77" strokeWidth="1.2" />
            <clipPath id={id + 'bus'}>
              <path d="M122 195L122 145Q124 124 140 122L179 115 208 112 240 102 265 99 355 104
                Q372 105 375 122L384 129 385 151 379 152 382 203 372 216 369 227 334 228 326 223
                265 220 255 226 238 226 233 216 151 214 136 211 129 200Z" />
            </clipPath>
            <g clipPath={ref('bus')}>
              <image href={sceneArt('stop')} width="1672" height="940" x="-1096" y="-360" />
            </g>
            {[308, 369].map(x => <ellipse key={x} fill={ref('beam')} cx={x} cy="193" rx="24" ry="16" />)}
          </svg>
        </div>
        {[[142, 214], [247, 226]].map(([x, y]) =>
          <div className={styles.spray} key={x} style={street.box(x - 60, y - 14, 66, 18)}>
            <svg viewBox="-60 -14 66 18">
              <path d="M3 2Q-13 4 -51 0L-28 -2 -36 -5 -21 -3 -24 -9 -10 -3 -12 -6Z" fill="#fff4cc" />
            </svg>
          </div>)}
      </div>
    </div>
  </div>
}
