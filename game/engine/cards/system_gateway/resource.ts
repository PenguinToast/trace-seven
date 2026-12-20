import { publicQuote } from '../shared/abilityDisplay.ts'
import { needUnused } from '../../activated.ts'
import { addCounters } from '../shared/counters.ts'
import { ask } from '../../effects.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { optionalWhen, type Definition, type Game, type Site, type Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { central, click, load, ownerTurn, source, take, takeByClick } from '../shared/gateway.ts'
import { runEvent } from '../shared/runs.ts'

const freshCentral = (s: Site, g: Game) => central(s.id) && !g.flags['ran:' + s.id]

const extraBasicDraw = 1
const redPayout = 3, smartwareDeposit = 3

export const resourceCards: Record<string, Definition> = {
  cookbook: {
    when: { install: (g, p, t) => t?.card.type === 'program' && t.card.subtypes.includes('virus') },
    on: {
      // A virus may check its counters during its own install (Tranquilizer).
      install: optionalWhen((_g, _p, t) => t?.zone === 'installed', function* (g, p, t) {
        if (!t) return
        return yield* cookbookCounterConfirm({ g, p, t })
      }),
    },
  },
  red_team: {
    runnerPayoff: { credits: true },
    install: load(12, 'install'),
    when: { success: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server] },
    on: { success: take(redPayout, true) },
    abilities: click(
      publicQuote((_g, p) => ({
        effect: msg('Run a central you haven’t run this turn'), cue: 'run',
        detail: joinMessages([msg('Take {0}₡ on success', Math.min(redPayout, p.counters.credit || 0)), msg('Trashed when empty')]),
      })),
      msg('Run'),
      runEvent('red_team', freshCentral),
      g => g.servers.some(s => freshCentral(s, g)) ? undefined : msg('You have run every central server this turn.'),
    ),
  },
  telework_contract: {
    ai: { economyAction: { clicks: 1, credits: 3, fromCounters: true } },
    turnLimits: [turnLimit('Payout')],
    install: load(9, 'install'),
    abilities: takeByClick(3, needUnused),
  },
  smartware_distributor: {
    runnerPayoff: { credits: true },
    abilities: click(
      { effect: msg('Place {0}₡', smartwareDeposit), detail: msg('When your turn begins, take 1[credit] from this resource.') },
      msg('Place {0}₡', smartwareDeposit), load(smartwareDeposit, 'click'),
    ),
    when: { turnStart: (g, p) => ownerTurn(g, p) && !!p.counters.credit },
    on: { turnStart: take(1) },
  },
  verbal_plasticity: {
    ai: { extraBasicDraw },
    turnLimits: [turnLimit('Extra card', g => g.flags.basicDraw, ownerTurn)],
    mod: { basicDraw: (g) => (g.flags.basicDraw ? 0 : extraBasicDraw) },
  },
}

const cookbookCounterConfirm = ask({ card: 'cookbook', choose: 'add-virus-counter' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => g.yes('runner', msg('Place 1 virus on {0}?', cardName(t)), p),
  function* ({ g, p, t }, place) {
    if (place) addCounters(g, t, 'virus', 1, p)
  })
