import type { Side } from '../types.ts'
import type { Piece } from './api.ts'
import type { Viewer } from './projection.ts'

function rights(viewer: Viewer, seat: Side) {
  return {
    owner: viewer === seat, hand: viewer === seat || viewer === 'omni', deckOrder: viewer === 'omni',
    breachedHQ: viewer === 'runner' && seat === 'corp',
    openGrip: seat === 'runner' && viewer !== seat && viewer !== 'omni',
    hidden: viewer === 'spectator' ? 'hidden-' + seat + '-' : 'hidden-',
    advancementHints: viewer === 'corp' || viewer === 'omni',
  }
}

function pair(viewer: Viewer) {
  return { corp: rights(viewer, 'corp'), runner: rights(viewer, 'runner') }
}

export const playerRights = {
  corp: pair('corp'), runner: pair('runner'), omni: pair('omni'), spectator: pair('spectator'),
}

// Remembering a derezzed installation allows a seenId only. It never grants
// the viewer a visible face in the log, in choices or on a hosted source.
export const visible = 1, remembered = 2
export function cardVisibility(viewer: Viewer, p: Piece) {
  if (viewer === 'omni' || p.owner === viewer || p.faceup || p.rezzed || p.zone === 'identity' || p.zone === 'scored')
    return visible
  return viewer === 'runner' && p.owner === 'corp' && p.zone === 'installed' && p.server && p.marks.runnerSeen
    ? remembered : 0
}
