import { type CardContext, type Game, type Piece } from '../../api.ts'
import { ask, mechanic } from '../../effects.ts'
import { msg } from '../../messages.ts'

type Target = CardContext & { t: Piece }
const exposed = mechanic('expose', function* ({ g, p, t }: Target) {
  if (t.marks.preventExpose || g.mod('noExpose', t)) {
    delete t.marks.preventExpose
    return
  }
  if (t.zone !== 'installed' || t.rezzed || t.faceup) return
  g.flags['exposedBy:' + t.uid] = g.serial
  g.revealCards('runner', [t], { by: p })
  return yield* g.emit('expose', t)
}, child => child.event === 'beforeExpose')
export const expose = (g: Game, p: Piece, t: Piece) =>
  exposed.resolve({ g, p, t }, g.emit('beforeExpose', t))

export function exposeChoice(id: string) {
  return ask({ card: id, choose: 'expose' },
    ({ g, p }: CardContext) => g.pick('runner', msg('Expose'), g.installed('corp').filter(t => !t.rezzed && !t.faceup && !g.mod('noExpose', t)), false, p),
    function* (data, t) {
      if (t) return yield* expose(data.g, data.p, t)
    })
}
