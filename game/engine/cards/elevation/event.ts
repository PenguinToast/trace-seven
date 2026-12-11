import { placeOnDeck } from '../shared/deck.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { describe } from '../../actionTerms.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { preventRunEnd } from '../../pieces.ts'
import { redirectRun } from '../../run.ts'
import { runLimit, isRunSource } from '../../runLimits.ts'
import {
  C,
  R,
  freeRun,
  gain,
  defineInstall,
  amounts,
  prog,
  runAt,
  sample,
  site,
} from '../shared/events.ts'

const charmTargets = (g: Game, event: Piece) => g.installed(C).filter(t =>
  t.rezzed && event.marks[t.id] && !g.mod('cannotTrash', t) &&
  g.mod('trashGrip', t) <= g.runner.hand.length)

const cleanGetaway = { success: 6 }

export const eventCards: Record<string, Definition> = {
  charm_offensive: {
    play: runAt('archives'),
    recordsAccess: true,
    // A later steal can recover an unseen copy or rez a new target.
    // Never test the identity of a facedown installed card here.
    when: {
      access: (g, p, q) => q?.zone === 'discard' && !p.marks[q.id] &&
        ['ice', 'upgrade', 'asset'].includes(q.card.type) &&
        g.installed(C).some(t => t.rezzed ? t.id === q.id : (t.card.type === 'ice') === (q.card.type === 'ice')),
    },
    on: {
      access: orderAs('fixed', function* (_g, p, q) { p.marks[q!.id] = 1 }),
      runEnd: orderAs((g, p) => charmTargets(g, p).length ? undefined : 'unavailable', function* (g, p) {
        return yield* charmOffensiveTrashCardTarget({ g, p })
      }),
    },
  },
  scrounge: {
    play: function* (g) {
      return yield* scroungeRule.resolve({ g }, scroungeInstall({ g }))
    },
  },
  shred: {
    runLimits: [runLimit('First Corp stop', g => g.run!.flags.corpEndAttempts, isRunSource)],
    orderText: { wouldEndRun: g => {
      const n = site(g)?.root.length ?? 0
      if (!n) return msg('Empty root. The Corp can end the run for free.')
      if (n > g.corp.hand.length) return msg('Too few HQ cards for the Corp to pay. Keep running.')
      return n === 1 ? msg('To end the run, Corp must reveal and trash {0} random card from HQ.', n)
        : msg('To end the run, Corp must reveal and trash {0} random cards from HQ.', n)
    } },
    play: freeRun,
    mod: { interceptEndRun: (g) => g.run?.flags.corpEndAttempts ? 0 : 1 },
    when: { wouldEndRun: (g) => !g.run?.flags.runnerEnd && g.run?.flags.corpEndAttempts === 1 },
    on: {
      wouldEndRun: function* (g, p, t) {
        const trashCount = site(g)?.root.length ?? 0
        if (trashCount > g.corp.hand.length) return preventRunEnd(g, p, t)
        return yield* shredPaymentConfirm({ g, p, trashCount, t })
      },
    },
  },
  clean_getaway: {
    ai: { runIncome: cleanGetaway },
    play: freeRun,
    on: { success: orderAs('fixed', gain(R, cleanGetaway.success)) },
  },
  lie_low: {
    play: function* (g, p) {
      return yield* lieLowResolveModeChoice({ g, p })
    },
  },
  maintenance_access: {
    approachTargets: g => g.run?.server === 'archives' ? ['hq'] : undefined,
    play: runAt('archives'),
    on: {
      beforeApproach: function* (g) {
        if (g.run?.server === 'archives') redirectRun(g, 'hq', 'inside', L.run(L.text('Runner redirects the run to {server}', { server: L.msg('HQ') })))
      },
    },
  },
  transfer_of_wealth: {
    when: { success: (g) => g.run?.server === 'hq' },
    play: runAt('hq'),
    on: {
      success: function* (g) {
        const loss = Math.min(3, g.corp.credits)
        g.gain(C, -loss)
        return yield* transferOfWealthRule.resolve({ g, amount: 2 * loss }, g.tag(1))
      },
    },
  },
  illumination: {
    when: { success: (g) => g.run?.server === 'rd' },
    play: runAt('rd'),
    on: {
      success: orderAs(g => g.runner.hand.length ? undefined : 'unavailable', function* (g) {
        return yield* illuminationInstall(g, 3)
      }),
    },
  },
  ritual: {
    ai: { drawRemainingClicks: true },
    play: function* (g) {
      yield* g.draw(R, g.runner.clicks)
    },
  },
}

const charmOffensiveTrashCardTarget = ask({ card: 'charm_offensive', choose: 'rezzed-copy-to-trash' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash a rezzed copy?'), charmTargets(g, p), true, p),
  function* ({ g }, q): Flow {
    if (q) yield* g.trashMany([q], R)
  })

const scroungeRule = cardRule('scrounge', function* ({ g }: { g: Game }): Flow {
    return yield* scroungeBottomCardTarget({ g })
  }, { owns: child => child.choice === 'install-card' || child.install })

const lieLowResolveModeChoice = ask({ card: 'lie_low', choose: 'draw-or-remove-tags' },
  ({ g, p }: CardContext) => g.choose(
    R,
    msg('Choose one effect'),
    [
      { value: 'draw', ...labeled(msg('Draw 4 cards')) },
      { value: 'remove-tags', ...(g.runner.tags ? labeled(msg('Remove up to 2 tags')) :
        describe('Remove tags · no tags', { effect: msg('Remove up to 2 tags'), detail: msg('No tags') })) },
    ],
    p, 'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (answer === 0) return yield* g.draw(R, 4)
    if (g.runner.tags) return yield* lieLowAmount({ g, p })
    return yield* g.removeTags(0, p)
  })

const transferOfWealthRule = cardRule('transfer_of_wealth', function* ({ g, amount }: { g: Game; amount: number }): Flow {
  g.gain('runner', amount)
}, { owns: child => child.tag })

const scroungeBottomCardTarget = ask({ card: 'scrounge', choose: 'program-for-bottom-of-stack' },
  ({ g }: { g: Game }) => g.pick(
    R,
    msg('Put a program on the bottom of the stack?'),
    g.runner.discard.filter(prog),
    true,
    undefined,
    { purpose: 'discard' },
  ),
  function* ({ g }, q): Flow {
    if (q) placeOnDeck(g, q, 'bottom')
  })

const shredPaymentConfirm = ask({ card: 'shred', choose: 'reveal-and-trash-to-end-run' },
  ({ g, p, trashCount }: { g: Game; p: Piece; trashCount: number; t: Piece | undefined }) => {
    const count = trashCount === 1 ? msg('{0} random HQ card', trashCount) : msg('{0} random HQ cards', trashCount)
    return g.yes(C, {
      prompt: trashCount
        ? msg('Reveal and trash {0} to get past Shred? That’s one card for each in the root.', count)
        : msg('The root is empty. Shred costs you no HQ cards. Let the run end?'),
      yes: trashCount ? msg('Reveal and trash {0}', count) : msg('Let the run end'),
      no: msg('Let the run continue'),
    }, p)
  },
  function* ({ g, p, t, trashCount }, pay): Flow {
    if (!pay) return preventRunEnd(g, p, t)
    const set = sample(g, g.corp.hand, trashCount)
    g.revealCards(C, set)
    yield* g.trashMany(set, C, 'faceup')
  })

function* illuminationInstall(g: Game, remaining: number): Flow {
  return yield* illuminationRule.resolve({ installed: null, g, remaining }, illuminationCard({ g }))
}

const illuminationRule = cardRule('illumination', function* (state: { g: Game; remaining: number; installed: Piece | null }): Flow {
  const { g, remaining } = state
  const installed = state.installed ?? undefined
  if (installed && remaining > 1) return yield* illuminationInstall(g, remaining - 1)
}, { owns: child => child.choice === 'install-card' || child.install }, undefined, (state, event) => {
  if (event.kind === 'installed') state.installed = event.card
})

const lieLowAmount = ask({ card: 'lie_low', choose: 'tags-to-remove' },
  ({ g }: CardContext) => g.choose(R, msg('How many tags will you remove?'), amounts(Math.min(g.runner.tags, 2))),
  ({ g, p }, count) => g.removeTags(count, p))

const scroungeInstall = defineInstall('scrounge', R, ({ g }) => ({
  cards: g.runner.discard.filter(prog), optional: false,
}))

const illuminationCard = defineInstall('illumination', R, ({ g }) => ({
  cards: g.runner.hand, discount: 1,
}))
