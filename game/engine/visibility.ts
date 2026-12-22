import type { Side } from '../types.ts'
import type { Piece } from './api.ts'
import { viewerBit } from './observables.ts'
import type { Viewer } from './projection.ts'

function load(path: string) {
  const { dlopen } = process.getBuiltinModule('node:module').createRequire(import.meta.url)('bun:ffi')
  return dlopen(path, {
    trace7_player_rights: { args: ['u8', 'u8'], returns: 'u8' },
    trace7_card_visibility: { args: ['u8', 'u8', 'u8', 'u8'], returns: 'u8' },
  }).symbols as {
    trace7_player_rights(viewer: number, seat: number): number
    trace7_card_visibility(viewer: number, owner: number, zone: number, flags: number): number
  }
}

const native = typeof process !== 'undefined' && process.versions?.bun && process.env.TRACE7_NATIVE_ARCHIVE
  ? load(process.env.TRACE7_NATIVE_ARCHIVE) : undefined

// Compute the eight fixed combinations once. Reading a player's rights
// during projection needs neither a foreign call nor a game-specific cache.
function rights(viewer: Viewer, seat: Side) {
  if (native) {
    const bits = native.trace7_player_rights(viewerBit[viewer], viewerBit[seat])
    return {
      owner: !!(bits & 1), hand: !!(bits & 2), deckOrder: !!(bits & 4),
      breachedHQ: !!(bits & 8), openGrip: !!(bits & 16),
      hidden: bits & 32 ? 'hidden-' + seat + '-' : 'hidden-',
      advancementHints: !!(bits & 64),
    }
  }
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
  if (native) {
    const zone = p.zone === 'identity' ? 1 : p.zone === 'scored' ? 2 : p.zone === 'installed' ? 3 : 0
    const flags = +p.faceup | (+p.rezzed << 1) | (p.server ? 4 : 0) | (p.marks.runnerSeen ? 8 : 0)
    return native.trace7_card_visibility(viewerBit[viewer], viewerBit[p.owner], zone, flags)
  }
  if (viewer === 'omni' || p.owner === viewer || p.faceup || p.rezzed || p.zone === 'identity' || p.zone === 'scored')
    return visible
  return viewer === 'runner' && p.owner === 'corp' && p.zone === 'installed' && p.server && p.marks.runnerSeen
    ? remembered : 0
}
