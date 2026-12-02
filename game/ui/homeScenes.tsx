import { memo } from 'react'
import { lamp, passing, patch, rain } from './art/atmosphere.tsx'
import type { Pose } from './art/cel.ts'
import type { HomeMode } from './homeActivity.ts'

export type HomeScene = HomeMode | 'welcome'
const art = { practice: 'skirmish', lobby: 'multiplayer', heist: 'heist', camp: 'campaign', puzzles: 'puzzles', welcome: 'welcome' }
export const tile = (mode: HomeMode) => '/home-art/' + art[mode] + '-tile.webp'
export const painting = (mode: HomeScene) => mode === 'camp' ? '/cel-cover.webp' : '/home-art/' + art[mode] + '.webp'

// Pin the light sources and scenery. Move the people on different cadences,
// including the hand considering the final piece of the puzzle.
export const poses: Record<HomeScene, Pose[]> = {
  welcome: [
    { area: [1364, 304, 250, 393], move: [-3, -6, -.011], eyes: [[1242, 283, 15, 8, -.18]], period: 5.6 },
  ],
  practice: [
    { area: [912, 444, 338, 430], move: [5, -6, .007], eyes: [[1043, 454, 24, 13, .23]] },
  ],
  lobby: [
    { area: [763, 294, 284, 365], move: [4, -5, -.015], eyes: [[880, 285, 18, 8, .28], [926, 313, 10, 6, .24]] },
    { area: [1401, 274, 280, 400], move: [-4, -6, .011], eyes: [[1308, 289, 19, 9, -.3]] },
    { area: [640, 650, 190, 205], move: [2, -7, .018], period: 5.3 },
  ],
  heist: [
    { area: [1430, 255, 307, 403], move: [-4, -5, .012], eyes: [[1325, 246, 31, 12, -.7], [1249, 326, 7, 9, -.8]] },
    { area: [962, 451, 215, 288], move: [2, -8, .008], period: 5.4 },
  ],
  camp: [
    { area: [874, 308, 343, 478], move: [4, -7, .009], eyes: [[976, 308, 33, 17, -.32], [1081, 277, 14, 16, -.45]] },
    { area: [1422, 246, 292, 395], move: [-5, -5, .008], eyes: [[1282, 273, 12, 10, -.16], [1363, 225, 30, 16, -.36]] },
  ],
  puzzles: [
    { area: [1388, 252, 255, 340], move: [-12, 5, -.008], period: 5.3 },
  ],
}

// A small aperture over the actual gold channels in the illustration.
function Circuit() {
  return <div className="puzzleCircuit" style={patch(300, 0, 330, 340)}>
    <svg viewBox="0 0 660 680" fill="none" strokeLinejoin="round" strokeLinecap="round">
      <path pathLength="100" d="M183 605 L292 633 281 504 378 522 371 410 180 376 169 263 215 230 119 213 211 152 361 179 412 137 368 130 427 88" />
      <path pathLength="100" d="M638 418 L570 483 574 528 521 582 515 423 562 379 559 294 526 286" />
    </svg>
  </div>
}

function details(mode: HomeScene) {
  switch (mode) {
    case 'welcome':
      return <>
        {lamp(255, 195, 144, 105, 'amber', 9, -2)}
        {passing(441, 199, 0, -184, 11, -3)}
        {passing(280, 306, 91, -17, 6, -2)}
        {lamp(435, 212, 39, 28, 'amber', 5.8)}
      </>
    case 'practice':
      return <>
        {rain(315, -30, 313, 245, .96, -9)}
        {rain(490, 270, 290, 230, .82, -9)}
        {lamp(649, 109, 86, 70, 'blue', 4.1, -1)}
        {lamp(748, 97, 80, 88, 'blue', 3.9)}
        {lamp(761, 210, 64, 95, 'blue', 3.9, -.45)}
      </>
    case 'lobby':
      return <>
        {rain(435, -20, 248, 154, 1.25, -2)}
        {lamp(503, 149, 86, 132, 'rose', 5.2, -1)}
        {lamp(714, 104, 41, 24, 'blue', 3.7)}
        {passing(542, 104, 88, -36, 6.4, -3)}
        {lamp(572, 206, 94, 29, 'rose', 4.3, -2)}
      </>
    case 'heist':
      return <>
        {rain(196, -30, 442, 341, .8, -11)}
        {rain(426, 148, 422, 312, .62, -11)}
        {lamp(518, 189, 83, 107, 'mint', 3.7, -.6)}
        {lamp(765, 121, 38, 34, 'mint', 3.7, -1.4)}
        {passing(287, 156, 104, 34, 5.5, -1.8)}
      </>
    case 'camp':
      return <>
        {rain(32, 16, 343, 360, .89, -10)}
        {rain(459, 5, 245, 311, .77, -10)}
        {lamp(84, 148, 218, 170, 'storm', 12, -2)}
        {lamp(569, 28, 31, 31, 'red', 4.1, -1)}
        {lamp(582, 8, 24, 24, 'red', 4.1)}
        {passing(121, 332, 88, 22, 5.5, -3)}
        {lamp(393, 389, 70, 40, 'red', 4.6)}
      </>
    case 'puzzles':
      return <>
        <Circuit />
        {lamp(566, 135, 103, 110, 'amber', 5.3, -1.5)}
        {lamp(550, 418, 249, 52, 'amber', 5.3, -1.4)}
      </>
  }
}

export const HomeAtmosphere = memo(function HomeAtmosphere({ mode }: { mode: HomeScene }) {
  return <div className="atmosphere">{details(mode)}</div>
})
