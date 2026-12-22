import type { CardContext, Definition, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { baseDesign } from '../../../reboot.ts'
import { canHostOnIce } from '../../installPlan.ts'
import { msg } from '../../messages.ts'
import { icePosition } from '../../pieces.ts'
import { defineInstall, R } from '../shared/events.ts'
import { central, click } from '../shared/gateway.ts'

const isPiece = (g: Game, t: Piece) => g.subtype(t, 'caissa')
function hosts(g: Game, p: Piece) {
  const from = p.host?.card.type === 'ice' ? p.host : undefined
  const origin = from && icePosition(g, from)
  const kind = baseDesign(p.id)
  return g.servers.flatMap(site => site.ice.filter((to, index) => {
    if (!canHostOnIce(to, p) || to === from) return false
    if (kind === 'pawn') return central(site.id) && site.ice.at(-1) === to
    if (g.hosted(to).some(t => isPiece(g, t))) return false
    if (!from) return true
    // An unpositioned host gives Rook no matching server or position.
    if (!origin) return kind !== 'rook'
    if (kind === 'rook') return origin.site === site || origin.index === index
    if (kind === 'bishop') return central(origin.site.id) !== central(site.id)
    return origin.site !== site || Math.abs(origin.index - index) > 1
  }))
}
function move(id: string) {
  const place = ask({ card: id, choose: 'host' },
    ({ g, p }: CardContext) => g.pick(R, msg('Choose a new host'), hosts(g, p), false, p),
    function* ({ g, p }, t) { if (t) g.rehost(t, p) })
  return click(msg('Choose a new host'), msg('Host'), (g, p) => place({ g, p }),
    (g, p) => hosts(g, p).length ? undefined : msg('No eligible ice'))
}
const freeMove = ask({ card: 'deep_red', choose: 'host' },
  ({ g, p, t }: CardContext & { t: Piece }) => g.pick(R, msg('Choose a new host'), hosts(g, t), true, p),
  function* ({ g, p, t }, q) { if (q) g.rehost(q, t, p) })
const promote = cardRule('pawn', defineInstall('pawn', R, ({ g, p }: CardContext) => ({
  cards: g.runner.hand.concat(g.runner.discard).filter(q => q !== p && isPiece(g, q)),
  source: p, discount: Infinity, optional: false,
})), child => child.trash)

export const caissa: Record<string, Definition> = {
  pawn: { abilities: move('pawn'), when: { success: (_g, p) => p.host?.card.type === 'ice' },
    on: { success: function* (g, p) {
      if (p.host?.card.type !== 'ice') return
      const position = icePosition(g, p.host)
      const inward = position && position.site.ice[position.index - 1]
      if (inward && canHostOnIce(inward, p)) g.rehost(inward, p)
      else return yield* promote.resolve({ g, p }, g.trash(p))
    } },
  },
  rook: { abilities: move('rook'), mod: { rezCost: (g, p, t) => {
    if (p.host?.card.type !== 'ice' || t?.card.type !== 'ice') return 0
    // CR 4.6.6k: “this server” follows the host even when the host has no position.
    const server = p.host.server ?? p.host.host?.server
    return server && icePosition(g, t)?.site.id === server ? 2 : 0
  } } },
  bishop: { abilities: move('bishop'), mod: { strength: (_g, p, t) => t?.card.type === 'ice' && t === p.host ? -2 : 0 } },
  deep_red: {
    mod: { caissaMemory: () => 3 },
    when: { install: (g, _p, t) => !!t && isPiece(g, t) && hosts(g, t).length > 0 },
    on: { install: (g, p, t) => freeMove({ g, p, t: t! }) },
  },
}
