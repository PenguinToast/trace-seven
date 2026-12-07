import { cardName, labeled, msg } from '../../messages.ts'
import type { Definition } from '../../api.ts'
import { duringRun, orderAs } from '../../api.ts'
import { gain, opMoney, source } from '../shared/gateway.ts'
import { runEvent } from '../shared/runs.ts'

export const eventCards: Record<string, Definition> = {
  wildcat_strike: {
    play: function* (g, p) {
      if (
        yield* g.choose(
          'corp',
          msg('Choose what the Runner receives'),
          [
            { value: 'gain', ...labeled(msg('Gain 6 credits')) },
            { value: 'draw', ...labeled(msg('Draw 4 cards')) },
          ],
          p,
          'mode',
        )
      )
        yield* g.draw('runner', 4)
      else yield* gain(6)(g, p)
    },
  },
  mutual_favor: {
    play: function* (g, p) {
      const t = yield* g.pick(
        'runner',
        msg('Reveal an icebreaker from your stack'),
        g.runner.deck.filter((t) => t.card.subtypes.includes('icebreaker')),
        true,
        p,
        {
          verb: 'Reveal',
          hint: g.flags.success ? msg('Add it to your grip or pay to install it now.') : msg('Shuffle your stack, then add it to your grip.'),
        },
      )
      if (t) g.move(t, 'other')
      g.shuffle('runner')
      if (t) {
        g.revealCards('runner', [t])
        if (
          g.flags.success &&
          g.canInstall(t) &&
          (yield* g.yes('runner', msg('Install {0} now?', cardName(t.card.title)), p))
        )
          yield* g.install(t)
        else g.move(t, 'hand')
      }
    },
  },
  tread_lightly: {
    play: runEvent(),
    mod: { rezCost: (g, p, t) => (source(g, p) && t?.card.type === 'ice' ? 3 : 0) },
  },
  creative_commission: {
    play: function* (g, p) {
      yield* gain(5)(g, p)
      if (g.runner.clicks) g.changeClicks('runner', -1, p)
    },
  },
  vrcation: {
    play: function* (g, p) {
      yield* g.draw('runner', 4)
      if (g.runner.clicks) g.changeClicks('runner', -1, p)
    },
  },
  jailbreak: {
    ai: { access: { when: 'source', cards: 1 } },
    accessBonus: (g, p, { success }) => success && g.run?.source === p && g.run.flags['eligible:' + success] ? 1 : 0,
    readsStackOnSuccess: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server],
    play: runEvent(s => s.id === 'hq' || s.id === 'rd'),
    when: { success: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server] },
    on: {
      success: orderAs('runnerDraw', function* (g) {
        yield* g.draw('runner', 1)
        g.run!.extra++
      }),
    },
  },
  overclock: { creditFor: (g, p) => duringRun(g) && source(g, p), play: runEvent(undefined, 5) },
  sure_gamble: opMoney(9),
}
