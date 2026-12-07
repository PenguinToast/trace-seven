import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { preventRunEnd } from '../../pieces.ts'
import { redirectRun } from '../../run.ts'
import { runLimit, isRunSource } from '../../runLimits.ts'
import {
  C,
  R,
  bottom,
  freeRun,
  gain,
  install,
  number,
  prog,
  runAt,
  sample,
  site,
} from '../shared/events.ts'

const charmTargets = (g: Game, event: Piece) => g.installed(C).filter(t =>
  t.rezzed && event.marks[t.id] && !g.mod('cannotTrash', t) &&
  g.mod('trashGrip', t) <= g.runner.hand.length)

export const eventCards: Record<string, Definition> = {
  charm_offensive: {
    play: runAt('archives'),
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
        return yield* follow(g.pick(R, msg('Trash a rezzed copy?'), charmTargets(g, p), true, p), charmOffensiveTrashCard, { g })
      }),
    },
  },
  scrounge: {
    play: function* (g) {
      return yield* follow(install(g, R, g.runner.discard.filter(prog), 0, false), scroungeChooseProgram, { g })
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
        const n = site(g)?.root.length ?? 0
        const count = n === 1 ? msg('{0} random HQ card', n) : msg('{0} random HQ cards', n)
        if (n > g.corp.hand.length) return preventRunEnd(g, p, t)
        return yield* follow(g.yes(C, {
          prompt: n
            ? msg('Reveal and trash {0} to get past Shred? That’s one card for each in the root.', count)
            : msg('The root is empty. Shred costs you no HQ cards. Let the run end?'),
          yes: n ? msg('Reveal and trash {0}', count) : msg('Let the run end'),
          no: msg('Let the run continue'),
        }, p), shredPayment, { g, p, t, n })
      },
    },
  },
  clean_getaway: { play: freeRun, on: { success: orderAs('fixed', gain(R, 6)) } },
  lie_low: {
    play: function* (g, p) {
      return yield* follow(g.choose(
          R,
          msg('Choose one effect'),
          [
            { value: 'draw', ...labeled(msg('Draw 4 cards')) },
            { value: 'remove-tags', ...labeled(msg(g.runner.tags ? 'Remove up to 2 tags' : 'Remove tags · no tags')) },
          ],
          p, 'mode',
        ), lieLowResolveMode, { g, p })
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
        return yield* follow(g.tag(1), transferGainCredits, { g, loss })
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
    play: function* (g) {
      yield* g.draw(R, g.runner.clicks)
    },
  },
}

const charmOffensiveTrashCard = after('charm_offensive', 'trash-card',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.trashMany([q], R)
  })

const scroungeChooseProgram = after('scrounge', 'choose-program',
  function* ({ g }: { g: Game }): Flow {
    return yield* follow(g.pick(
      R,
      msg('Put a program on the bottom of the stack?'),
      g.runner.discard.filter(prog),
      true,
      undefined,
      { purpose: 'discard' },
    ), scroungeBottomCard, { g })
  })

const lieLowResolveMode = after('lie_low', 'resolve-mode',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    if (answer === 0) return yield* g.draw(R, 4)
    return yield* follow(number(g, R, msg('How many tags will you remove?'), Math.min(g.runner.tags, 2)),
      lieLowRemoveTags, { g, p })
  })

const transferGainCredits = after('transfer_of_wealth', 'gain-credits',
  function* ({ g, loss }: { g: Game; loss: number }): Flow {
    g.gain(R, 2 * loss)
  })

const scroungeBottomCard = after('scrounge', 'bottom-card',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) bottom(g, q)
  })

const shredPayment = after('shred', 'end-run-cost',
  function* ({ g, p, t, n }: { g: Game; p: Piece; t?: Piece; n: number }, pay: boolean): Flow {
    if (!pay) return preventRunEnd(g, p, t)
    const set = sample(g, g.corp.hand, n)
    g.revealCards(C, set)
    yield* g.trashMany(set, C, 'faceup')
  })

function* illuminationInstall(g: Game, remaining: number): Flow {
  return yield* follow(install(g, R, g.runner.hand, 1), illuminationInstalled, { g, remaining })
}

const illuminationInstalled = after('illumination', 'install-another',
  function* ({ g, remaining }: { g: Game; remaining: number }, installed?: Piece): Flow {
    if (installed && remaining > 1) return yield* illuminationInstall(g, remaining - 1)
  })

const lieLowRemoveTags = after('lie_low', 'remove-tags',
  ({ g, p }: { g: Game; p: Piece }, count: number) => g.removeTags(count, p))
