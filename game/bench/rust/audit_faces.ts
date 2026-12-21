/** E936. Minimal board for the private compact-9 audit. Only the deciding
 * player, never a spectator. The enclosing Match checks focus and access
 * before entering here. Keep visibility and live rules in the TS engine. */
import type { Game, Piece } from '../../engine/api.ts'
import { describeSub, displayedIce, displayedSubs, replacementSub } from '../../engine/encounterSubs.ts'
import { winGoal } from '../../engine/playerStats.ts'
import { displayedIceTypes, hqVisible, isVisible } from '../../engine/projection.ts'
import type { Face, Player, Side, View } from '../../types.ts'

export function compactBoard(g: Game & { goal: number }, viewer: Side):
  Pick<View, 'corp' | 'runner' | 'rig' | 'servers'> {
  const r = g.run
  const replacement = r?.phase === 'encounter-ice' && r.subs.length ? replacementSub(g) : undefined
  function face(p: Piece): Face {
    const f: Face = { uid: p.uid }
    if (p.rezzed) f.rezzed = true
    if (Object.keys(p.counters).length) f.counters = { ...p.counters }
    if (p.zone === 'installed') {
      const children = g.hosted(p)
      if (children.length) f.hosted = children.map(face)
    }
    if (isVisible(viewer, p)) {
      f.id = p.id
      if (!p.faceup && !p.rezzed && (p.zone === 'hosted' ||
          p.owner === 'corp' && (p.zone === 'installed' || p.zone === 'discard'))) f.facedown = true
      if (p.zone === 'installed' && p.card.strength !== null) f.strength = g.strength(p)
      if (p.zone === 'installed' && p.card.type === 'ice') {
        if (r && displayedIce(r) === p) f.iceTypes = displayedIceTypes.filter(type => g.subtype(p, type))
        f.subs = displayedSubs(g, p, replacement, (s, noEnd, row) => ({
          ...describeSub(s, noEnd), broken: !!row?.broken, fired: !!row?.fired,
          ...((row ?? s).native === false && { granted: true }),
        }))
      }
    } else if (viewer === 'runner' && p.owner === 'corp' && p.zone === 'installed' && p.server && p.marks.runnerSeen) {
      f.seenId = p.id
    }
    return f
  }
  function player(side: Side): Player {
    const p = g[side]
    // A hidden hand never exposes a stable UID. Preserve the narrow exception
    // for this breach only, with the same UID as the ordinary projection.
    const hand = viewer === side ? p.hand.map(face) : p.hand.map((q, index) => {
      if (viewer !== 'runner' || !hqVisible(g, q)) return { uid: 'hidden-' + index }
      return { ...face(q), id: q.id }
    })
    const result: Player = {
      identity: face(p.identity), hand, deck: p.deck.length, discard: p.discard.map(face),
      scored: p.scored.map(face), other: p.other.filter(q => !q.host).map(face),
      clicks: p.clicks, credits: p.credits, points: p.points, goal: winGoal(g, side),
      handSize: g.handSize(side),
    }
    if (side === 'corp') result.badPub = p.badPub
    else {
      result.tags = p.tags
      result.memory = g.memory()
      result.maxMemory = g.maxMemory()
    }
    return result
  }
  return {
    corp: player('corp'), runner: player('runner'),
    rig: g.rig.filter(p => !p.host).map(face),
    servers: g.servers.map(({ id, label, ice, root }) => ({
      id, label, marked: !!g.flags['mark:' + id], ice: ice.map(face), root: root.map(face),
    })),
  }
}
