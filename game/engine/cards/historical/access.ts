import type { Definition } from '../../api.ts'
import { source } from '../shared/gateway.ts'

export const access = (server: string, amount: number, event = false): Definition => ({
  mod: { access: (g, p) => g.run?.flags['breaching:' + server] &&
    (!event || (source(g, p) && g.run.successful && g.run.server === server)) ? amount : 0 },
  accessBonus: (g, p, view) => view.server === server && (!event || (view.success === server && source(g, p))) ? amount : 0,
})
