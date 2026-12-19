import { mechanic } from '../../effects.ts'
import type { CardContext, Flow, Piece } from '../../api.ts'

export const devaFinish = mechanic('swap-program', function*({ g, p, q, host, paid }: CardContext & { q: Piece; host?: Piece; paid?: true }): Flow {
  if (!paid) return yield* devaFinish.resolve({ g, p, q, host, paid: true }, g.uninstall(p, 'hand'))
  if (host) q.host = host
  yield* g.install(q, undefined, Infinity)
}, (child, { p, paid }) => paid ? child.trash : child.pays('runner', p, 2, 'ability'))
