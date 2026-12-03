import { useId } from 'react'
import { homeArt } from './sources.ts'
import * as styles from './puzzleHand.module.css'

// The fingers and piece share a single cutout. Trace the key where it
// overlaps the cube, leaving the dark gaps between fingers on the same cel.
export function PuzzleHand() {
  const clip = useId()
  return <svg className={styles.puzzleHand} viewBox="1172 0 500 670" preserveAspectRatio="none" aria-hidden="true">
    <clipPath id={clip}>
      <path d="M1204 236 1226 227.4 1266 235.4 1268 220 1246 216 1249 184 1270 176 1289 179
        Q1284 160 1295 147 L1402 65 1519 18 1550 27 1672 90 V645 L1595 604
        Q1550 565 1514 510 L1486 480 1364 426 1262 345 1256 305 1274 286 1202 269.5 Z" />
    </clipPath>
    <image href={homeArt.puzzles.painting} width="1672" height="941" clipPath={`url(#${clip})`} />
  </svg>
}
