import type { CardContext, Definition, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { baseDesign } from '../../../reboot.ts'
import { canHostOnIce } from '../../installPlan.ts'
import { msg } from '../../messages.ts'
import { defineInstall, R } from '../shared/events.ts'
import { central, click, ice } from '../shared/gateway.ts'

const row = (g: Game, t: Piece) => g.servers.find(s => s.id === t.server)!.ice
const isPiece = (g: Game, t: Piece) => g.subtype(t, 'caissa')
function hosts(g: Game, p: Piece) {
  const from = p.host?.card.type === 'ice' ? p.host : undefined
  const kind = baseDesign(p.id)
  return ice(g).filter(to => {
    if (!canHostOnIce(to, p) || to === from) return false
    if (kind === 'pawn') return central(to.server!) && row(g, to).at(-1) === to
    if (g.hosted(to).some(t => isPiece(g, t))) return false
    if (!from) return true
    const same = from.server === to.server
    const distance = Math.abs(row(g, to).indexOf(to) - row(g, from).indexOf(from))
    if (kind === 'rook') return same || distance === 0
    if (kind === 'bishop') return central(from.server!) !== central(to.server!)
    return !same || distance > 1
  })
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
      const ice = row(g, p.host)
      const inward = ice[ice.indexOf(p.host) - 1]
      if (inward && canHostOnIce(inward, p)) g.rehost(inward, p)
      else return yield* promote.resolve({ g, p }, g.trash(p))
    } },
  },
  rook: { abilities: move('rook'), mod: { rezCost: (_g, p, t) =>
    p.host?.card.type === 'ice' && t?.card.type === 'ice' && p.host.server === t.server ? 2 : 0 } },
  bishop: { abilities: move('bishop'), mod: { strength: (_g, p, t) => t?.card.type === 'ice' && t === p.host ? -2 : 0 } },
  deep_red: {
    mod: { caissaMemory: () => 3 },
    when: { install: (g, _p, t) => !!t && isPiece(g, t) && hosts(g, t).length > 0 },
    on: { install: (g, p, t) => freeMove({ g, p, t: t! }) },
  },
}
