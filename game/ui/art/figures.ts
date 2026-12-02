import type { Line } from '../../story/index.ts'

// Paths and pivots use the painting’s 1672 × 940 coordinate system. A
// second contour cuts out a stationary object such as a hand or a radio.
export type Figure = {
  path: string
  pivot: [x: number, y: number]
  /** Lift in pixels at a shoulder 520 units above the pivot. */
  rise?: number
  /** For a reaching hand, horizontal travel 540 units from its wrist. */
  reach?: number
  period?: number
  speaker?: Line['speaker']
}
