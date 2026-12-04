import { useId } from 'react'
import * as styles from './puzzleKey.module.css'

// The loose piece is painted face-on. Its narrow top and right edges
// disappear as the front turns to lie along the right wall of the box.
const face = 'M1204 237L1267 249 1269.5 219 1247 215 1250 185 1305 196 1295 285 1202.5 269Z'
const sides = 'M1204 237L1226 227.5 1268 235 1267 250Z M1249 186L1270 176.5 1327 188 1318 276 1294 285 1304 196Z'

export function PuzzleKey({ art }: { art: string }) {
  const id = useId()
  return <g transform="translate(1295 285)">
    <g className={styles.turn}>
      <g transform="translate(-1295 -285)">
        <clipPath id={id + 'sides'}><path d={sides} /></clipPath>
        <clipPath id={id + 'face'}><path d={face} /></clipPath>
        <g className={styles.rim}><use href={art} clipPath={'url(#' + id + 'sides)'} /></g>
        <use href={art} clipPath={'url(#' + id + 'face)'} />
        <path className={styles.patina} d={face} fill="#612300" stroke="#250f02" strokeWidth="3" strokeLinejoin="round" />
        <path className={styles.edge} d="M1205 267L1208 239 1268 251 1274 219 1250 213 1253 187 1303 196"
          fill="none" stroke="#fff7b0" strokeWidth="3" />
      </g>
    </g>
  </g>
}

// The upper bevel closes over the recess. Project a patch of the original
// hammered brass onto the lid, keeping the lit channel between the teeth.
const lid = 'M1036 235L1108 166 1168 173 1108 249Z'

export function PuzzleSocket({ art }: { art: string }) {
  const id = useId()
  return <g className={styles.lock}>
    <clipPath id={id}><path d={lid} /></clipPath>
    <path d="M1107 248L1168 173 1173 278 1111 333Z" fill="#632700" stroke="#2e1407" strokeWidth="3" />
    <path d="M1108 254L1132 230 1134 245 1153 228 1154 257 1109 298Z" fill="#ffb72a" />
    <g clipPath={'url(#' + id + ')'}>
      <use href={art} transform="translate(1108 166) matrix(1.61 .04 .70 1.24 0 0) translate(-1066 -163)" />
      <path d={lid} fill="#ffb93b" opacity=".12" />
    </g>
    <path d={lid} fill="none" stroke="#321907" strokeWidth="3" strokeLinejoin="round" />
    <path d="M1040 234L1108 245 1166 174" fill="none" stroke="#ffdb7a" strokeWidth="2.5" />
  </g>
}
