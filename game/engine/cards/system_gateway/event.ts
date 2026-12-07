import { ask, after, follow, result } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { gain, opMoney, source } from '../shared/gateway.ts'
import { runEvent } from '../shared/runs.ts'

export const eventCards: Record<string, Definition> = {
  wildcat_strike: {
    play: function* (g, p) {
      return yield* wildcatReward({ g, p })
    },
  },
  mutual_favor: {
    play: function* (g, p) {
      return yield* mutualFavorBreaker({ g, p })
    },
  },
  tread_lightly: {
    ai: { iceRezModifier: { amount: 3 } },
    play: runEvent('tread_lightly'),
    mod: { rezCost: (g, p, t) => (source(g, p) && t?.card.type === 'ice' ? 3 : 0) },
  },
  creative_commission: {
    play: function* (g, p) {
      return yield* follow(gain(5)(g, p), commissionClick, { g, p })
    },
  },
  vrcation: {
    play: function* (g, p) {
      return yield* follow(g.draw('runner', 4), vrcationClick, { g, p })
    },
  },
  jailbreak: {
    ai: { access: { when: 'source', cards: 1 } },
    accessBonus: (g, p, { success }) => success && g.run?.source === p && g.run.flags['eligible:' + success] ? 1 : 0,
    readsStackOnSuccess: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server],
    play: runEvent('jailbreak', s => s.id === 'hq' || s.id === 'rd'),
    when: { success: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server] },
    on: {
      success: orderAs('runnerDraw', function* (g) {
        return yield* follow(g.draw('runner', 1), jailbreakAccess, { g })
      }),
    },
  },
  overclock: { creditFor: (g, p) => duringRun(g) && source(g, p), play: runEvent('overclock', undefined, 5) },
  sure_gamble: opMoney(9),
}

const wildcatReward = ask({ card: 'wildcat_strike', choose: 'credits-or-cards-for-runner', credits: 6, cards: 4 },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    msg('Choose what the Runner receives'),
    [
      { value: 'gain', ...labeled(msg('Gain 6 credits')) },
      { value: 'draw', ...labeled(msg('Draw 4 cards')) },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (answer)
      yield* g.draw('runner', 4)
    else yield* gain(6)(g, p)
  })

const mutualFavorBreaker = ask({ card: 'mutual_favor', choose: 'icebreaker-from-stack' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Reveal an icebreaker from your stack'),
    g.runner.deck.filter((t) => t.card.subtypes.includes('icebreaker')),
    true,
    p,
    {
      verb: 'Reveal',
      hint: g.flags.success ? msg('Add it to your grip or pay to install it now.') : msg('Shuffle your stack, then add it to your grip.'),
    },
  ),
  function* ({ g, p }, t): Flow {
    if (t) g.move(t, 'other')
    g.shuffle('runner')
    if (t) {
      g.revealCards('runner', [t])
      if (g.flags.success && g.canInstall(t)) {
        return yield* mutualFavorInstall({ g, p, t })
      }
      g.move(t, 'hand')
    }
  })

const mutualFavorInstall = ask({ card: 'mutual_favor', choose: 'install-or-add-to-grip' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => g.yes('runner', msg('Install {0} now?', cardName(t.card.title)), p),
  function* ({ g, t }, install): Flow {
    if (install) return yield* g.install(t)
    g.move(t, 'hand')
  })

const commissionClick = after({ card: 'creative_commission', do: 'lose-unspent-click', side: 'runner', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    if (g.runner.clicks) g.changeClicks('runner', -1, p)
  })

const vrcationClick = after({ card: 'vrcation', do: 'lose-unspent-click', side: 'runner', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    if (g.runner.clicks) g.changeClicks('runner', -1, p)
  })

const jailbreakAccess = result({ card: 'jailbreak', do: 'add-access', amount: 1 })
