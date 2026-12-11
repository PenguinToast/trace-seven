import { describe, gainCredits } from '../../actionTerms.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { gain, opMoney, source } from '../shared/gateway.ts'
import { grantAccess, runEvent } from '../shared/runs.ts'

const overclock = { funding: 5 }

const commission = { credits: 5, loseClick: true }
const vrcation = { draw: 4, loseClick: true }
const wildcatCredits = 6
const wildcatDraw = 4

export const eventCards: Record<string, Definition> = {
  wildcat_strike: {
    ai: { possibleDraw: wildcatDraw },
    play: function* (g, p) {
      return yield* wildcatReward({ g, p })
    },
  },
  mutual_favor: {
    ai: { findBreaker: true },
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
    ai: { refill: commission },
    play: function* (g, p) {
      g.gain('runner', commission.credits)
      if (g.runner.clicks) g.changeClicks('runner', -1, p)
    },
  },
  vrcation: {
    ai: { refill: vrcation },
    play: function* (g, p) {
      return yield* vrcationRule.resolve({ g, p }, g.draw('runner', vrcation.draw))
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
        return yield* jailbreakRule.resolve({ g }, g.draw('runner', 1))
      }),
    },
  },
  overclock: {
    ai: { runIncome: overclock },
    creditFor: (g, p) => duringRun(g) && source(g, p),
    play: runEvent('overclock', undefined, overclock.funding),
  },
  sure_gamble: opMoney(9),
}

const wildcatReward = ask({ card: 'wildcat_strike', choose: 'credits-or-cards-for-runner' },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    msg('Choose what the Runner receives'),
    [
      { value: 'gain', ...describe('Gain 6 credits', gainCredits(wildcatCredits)) },
      { value: 'draw', ...labeled(msg('Draw 4 cards')) },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (answer)
      yield* g.draw('runner', wildcatDraw)
    else yield* gain(wildcatCredits)(g, p)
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
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => g.yes('runner', msg('Install {0} now?', cardName(t)), p),
  function* ({ g, t }, install): Flow {
    if (install) return yield* g.install(t)
    g.move(t, 'hand')
  })

const vrcationRule = cardRule('vrcation', function* ({ g, p }: CardContext): Flow {
    if (g.runner.clicks) g.changeClicks('runner', -1, p)
  }, { owns: child => child.draw })

const jailbreakRule = cardRule('jailbreak', function* ({ g }: { g: Game }): Flow {
  grantAccess(g)
}, { owns: child => child.draw })
