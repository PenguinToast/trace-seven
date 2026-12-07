import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { msg } from '../../messages.ts'
import { secondRemoteRun } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece, Site } from '../../api.ts'
import {
  C,
  R,
  additionalCost,
  allCentrals,
  iced,
  searchAndInstall,
  prog,
  remote,
  remove,
  run,
  runAt,
  runOn,
  site,
} from '../shared/events.ts'

const main = (s: Site) => ['hq', 'rd'].includes(s.id)
const tailgateAccess = 2
const tailgateDiscount = 1

export const eventCards: Record<string, Definition> = {
  chain_reaction: {
    ai: { allCentrals: 'trash' },
    canPlay: allCentrals,
    play: function* (g) {
      return yield* follow(selectCards(g, R, msg('Trash 2 installed Corp cards'), g.installed(C), 2, {
        verb: 'Trash', purpose: 'trash', hint: msg('Then the Corp chooses 1 of your installed cards to trash.'),
      }), chainReactionPlayAfterSelectCardsTargets, { g })
    },
  },
  take_a_dive: {
    when: { success: (g) => g.run?.server === 'rd' || g.run?.server === 'hq' },
    play: runOn(main, { after: function* (g, p) { remove(g, p) } }),
    on: {
      success: orderAs(g => g.run?.flags.resolved ? undefined : 'inert', function* (g) {
        if (g.run?.flags.resolved) yield* g.badPublicity(1)
      }),
    },
  },
  kompromat: {
    playWarning: g => g.servers.some(iced) ? undefined : msg('No server with ice'),
    play: runOn(iced, { after: function* (g, p) { remove(g, p) } }),
    on: {
      runEnd: orderAs(g => g.run?.successful ? undefined : 'inert', function* (g, p) {
        if (!g.run?.successful) return
        return yield* follow(g.pick(
          C,
          msg('Derez ice to avoid 1 bad publicity?'),
          site(g)?.ice.filter((c) => c.rezzed) ?? [],
          true,
          p,
        ), kompromatOnRunEndAfterPick, { g, p })
      }),
    },
  },
  sell_out: additionalCost('resource', 4, 2),
  tailgate: {
    ai: { access: { server: 'hq', when: 'source', cards: tailgateAccess, discountPerIce: tailgateDiscount } },
    accessBonus: (_g, _p, { success }) => success === 'hq' ? tailgateAccess : 0,
    cost: (g) => -tailgateDiscount * g.servers[0].ice.length,
    play: runAt('hq'),
    when: { success: g => g.run?.server === 'hq' },
    on: {
      success: orderAs('fixed', function* (g) {
        g.run!.extra += tailgateAccess
      }),
    },
  },
  aircheck: {
    creditFor: () => true,
    play: runOn(main, {
      budget: 4,
      before: function (g, p) {
        g.flags.freezePool = 1
        g.store(p, 4)
      },
      after: function* (g) { g.flags.freezePool = 0 },
    }),
    when: { runEnd: (g, p) => g.run?.source === p && !p.marks.again && g.run.successful && g.servers.some(remote) },
    on: {
      runEnd: secondRemoteRun,
    },
  },
  beta_build: {
    choice: (g, p) => {
      const card = g.rig.find(q => q.marks['beta:' + p.uid])
      if (card) return { card, effect: msg('This program returns to the top of the stack when the run ends.') }
    },
    play: function* (g, p) {
      return yield* follow(searchAndInstall(
        g,
        g.runner.deck.filter((c) => prog(c) && !c.card.subtypes.includes('virus')),
        Infinity,
        p,
        msg('Install a non-virus program for free. It returns to the top of your stack after the run.'),
      ), betaBuildPlayAfterSearchAndInstall, { g, p })
    },
    when: { runEnd: (g, p) => g.run?.source === p },
    on: {
      runEnd: orderAs((g, p) => g.rig.some(q => q.marks['beta:' + p.uid]) ? undefined : 'inert', function* (g, p) {
        const q = g.rig.find((q) => q.marks['beta:' + p.uid])
        if (q) yield* g.uninstall(q, 'deck')
      }),
    },
  },
}

const chainReactionPlayAfterSelectCardsTargets = after('chain_reaction', 'play-after-select-cards-targets',
  function* ({ g }: { g: Game }, targets: Piece[]): Flow {
    return yield* follow(g.trashMany(targets, R), chainReactionPlayAfterTrashMany, { g })
  })

const kompromatOnRunEndAfterPick = after('kompromat', 'on-run-end-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      q.rezzed = false
      g.log(L.corp(L.text('Corp derezzes {card}', { card: L.card(q.card.title) }), L.card(p.card.title)))
      yield* g.emit('derez', q)
    } else yield* g.badPublicity(1)
  })

const betaBuildPlayAfterSearchAndInstall = after('beta_build', 'play-after-search-and-install',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) q.marks['beta:' + p.uid] = 1
    yield* run(g, p)
  })

const chainReactionPlayAfterTrashMany = after('chain_reaction', 'play-after-trash-many',
  function* ({ g }: { g: Game }): Flow {
    return yield* follow(g.pick(C, msg('Trash an installed Runner card'), g.rig, false, undefined, { purpose: 'trash' }), chainReactionPlayAfterPick, { g })
  })

const chainReactionPlayAfterPick = after('chain_reaction', 'play-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.trashMany([q], C)
  })
