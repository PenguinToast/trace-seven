import type { Definition } from '../../api.ts'
import { add, central, click, load, once, ownerTurn, runEvent, source, take } from '../shared/gateway.ts'

export const resourceCards: Record<string, Definition> = {
  cookbook: {
    when: { install: (g, p, t) => t?.card.type === 'program' && t.card.subtypes.includes('virus') },
    on: {
      install: function* (g, p, t) {
        if (t && (yield* g.yes('runner', 'Place 1 virus on ' + t.card.title + '?', p))) add(t, 'virus')
      },
    },
  },
  red_team: {
    install: load(12),
    when: { success: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server] },
    on: { success: take(3, true) },
    abilities: click(
      'Run a new central · take 3₡ on success',
      function* (g, p) {
        yield* runEvent(g.servers.filter((s) => central(s.id) && !g.flags['ran:' + s.id]).map((s) => s.id))(
          g,
          p,
        )
      },
      (g) => g.servers.some((s) => central(s.id) && !g.flags['ran:' + s.id]),
    ),
  },
  telework_contract: { install: load(9), abilities: click('Take 3 credits', take(3, true), once) },
  smartware_distributor: {
    abilities: click('Place 3 credits', load(3)),
    when: { turnStart: (g, p) => ownerTurn(g, p) && !!p.counters.credit },
    on: { turnStart: take(1) },
  },
  verbal_plasticity: { mod: { basicDraw: (g) => (g.flags.basicDraw ? 0 : 1) } },
}
