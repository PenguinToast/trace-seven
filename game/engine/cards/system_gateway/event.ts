import { after, follow } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { gain, opMoney, source } from '../shared/gateway.ts'
import { runEvent } from '../shared/runs.ts'

export const eventCards: Record<string, Definition> = {
  wildcat_strike: {
    play: function* (g, p) {
      return yield* follow(g.choose(
          'corp',
          msg('Choose what the Runner receives'),
          [
            { value: 'gain', ...labeled(msg('Gain 6 credits')) },
            { value: 'draw', ...labeled(msg('Draw 4 cards')) },
          ],
          p,
          'mode',
        ), wildcatStrikePlayAfterChoose, { g, p })
    },
  },
  mutual_favor: {
    play: function* (g, p) {
      return yield* follow(g.pick(
        'runner',
        msg('Reveal an icebreaker from your stack'),
        g.runner.deck.filter((t) => t.card.subtypes.includes('icebreaker')),
        true,
        p,
        {
          verb: 'Reveal',
          hint: g.flags.success ? msg('Add it to your grip or pay to install it now.') : msg('Shuffle your stack, then add it to your grip.'),
        },
      ), mutualFavorPlayAfterPick, { g, p })
    },
  },
  tread_lightly: {
    ai: { iceRezModifier: { amount: 3 } },
    play: runEvent(),
    mod: { rezCost: (g, p, t) => (source(g, p) && t?.card.type === 'ice' ? 3 : 0) },
  },
  creative_commission: {
    play: function* (g, p) {
      return yield* follow(gain(5)(g, p), creativeCommissionPlayAfterGain5, { g, p })
    },
  },
  vrcation: {
    play: function* (g, p) {
      return yield* follow(g.draw('runner', 4), vrcationPlayAfterDraw, { g, p })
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
        return yield* follow(g.draw('runner', 1), jailbreakOnSuccessAfterDraw, { g })
      }),
    },
  },
  overclock: { creditFor: (g, p) => duringRun(g) && source(g, p), play: runEvent(undefined, 5) },
  sure_gamble: opMoney(9),
}

const wildcatStrikePlayAfterChoose = after('wildcat_strike', 'play-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    if (answer)
      yield* g.draw('runner', 4)
    else yield* gain(6)(g, p)
  })

const mutualFavorPlayAfterPick = after('mutual_favor', 'play-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, t: Piece | undefined): Flow {
    if (t) g.move(t, 'other')
    g.shuffle('runner')
    if (t) {
      g.revealCards('runner', [t])
      if (g.flags.success && g.canInstall(t)) {
        const install = g.yes('runner', msg('Install {0} now?', cardName(t.card.title)), p)
        return yield* follow(install, mutualFavorInstall, { g, t })
      }
      g.move(t, 'hand')
    }
  })

const mutualFavorInstall = after('mutual_favor', 'install',
  function* ({ g, t }: { g: Game; t: Piece }, install: boolean): Flow {
    if (install) return yield* g.install(t)
    g.move(t, 'hand')
  })

const creativeCommissionPlayAfterGain5 = after('creative_commission', 'play-after-gain5',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    if (g.runner.clicks) g.changeClicks('runner', -1, p)
  })

const vrcationPlayAfterDraw = after('vrcation', 'play-after-draw',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    if (g.runner.clicks) g.changeClicks('runner', -1, p)
  })

const jailbreakOnSuccessAfterDraw = after('jailbreak', 'on-success-after-draw',
  function* ({ g }: { g: Game }): Flow {
    g.run!.extra++
  })
