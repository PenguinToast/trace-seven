import { setDerezzed } from '../../pieces.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { msg } from '../../messages.ts'
import { grantAccess, secondRemoteRun } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece, Site } from '../../api.ts'
import {
  C,
  R,
  additionalCost,
  needAllCentrals,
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
const aircheckCredits = 4
const tailgateAccess = 2
const tailgateDiscount = 1

export const eventCards: Record<string, Definition> = {
  chain_reaction: {
    ai: { allCentrals: 'trash' },
    playRestriction: needAllCentrals,
    play: function* (g) {
      return yield* chainTargets({ g })
    },
  },
  take_a_dive: {
    when: { success: (g) => g.run?.server === 'rd' || g.run?.server === 'hq' },
    play: runOn('take_a_dive', main, {
      runEnd: cardRule('take_a_dive', function* ({ g, p }: CardContext): Flow { remove(g, p) }, { owns: child => child.running }),
    }),
    on: {
      success: orderAs(g => g.run?.flags.resolved ? undefined : 'inert', function* (g) {
        if (g.run?.flags.resolved) yield* g.badPublicity(1)
      }),
    },
  },
  kompromat: {
    play: runOn('kompromat', iced, {
      empty: msg('No server has ice.'),
      runEnd: cardRule('kompromat', function* ({ g, p }: CardContext): Flow { remove(g, p) }, { owns: child => child.running }),
    }),
    on: {
      runEnd: orderAs(g => g.run?.successful ? undefined : 'inert', function* (g, p) {
        if (!g.run?.successful) return
        return yield* kompromatDerez({ g, p })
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
        grantAccess(g, tailgateAccess)
      }),
    },
  },
  aircheck: {
    creditFor: () => true,
    play: runOn('aircheck', main, {
      budget: aircheckCredits,
      before: function (g, p) {
        g.flags.freezePool = 1
        g.store(p, aircheckCredits, 'play')
      },
      runEnd: cardRule('aircheck', function* ({ g }: CardContext): Flow { g.flags.freezePool = 0 }, {
        owns: child => child.origin === 'play' && child.running,
        allows: child => child.running,
      }),
    }),
    when: { runEnd: (g, p) => g.run?.source === p && !p.marks.again && g.run.successful && g.servers.some(remote) },
    on: {
      runEnd: secondRemoteRun,
    },
  },
  beta_build: {
    choice: (g, p) => {
      const card = g.rig.find(q => q.marks['beta:' + p.uid])
      if (card) return { card, leavesAtRunEnd: true, effect: msg('This program returns to the top of the stack when the run ends.') }
    },
    play: function* (g, p) {
      return yield* betaBuildRule.resolve({ installed: null, g, p }, betaProgram({ g, p }))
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

const chainTargets = selectCards('chain_reaction',
  ({ g }: { g: Game }) => ({
    side: R, pieces: g.installed(C), count: 2,
    prompt: msg('Trash 2 installed Corp cards'),
    verb: 'Trash', purpose: 'trash', hint: msg('Then the Corp chooses 1 of your installed cards to trash.'),
  }),
  function* ({ g }: { g: Game }, targets: Piece[]): Flow {
    return yield* chainReactionRule.resolve({ g }, g.trashMany(targets, R))
  })

const kompromatDerez = ask({ card: 'kompromat', choose: 'derez-ice-or-take-bad-publicity' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Derez ice to avoid 1 bad publicity?'),
    site(g)?.ice.filter((c) => c.rezzed) ?? [],
    true,
    p,
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      setDerezzed(g, q, 'corp')
      g.logBoard({ kind: 'derez', uid: q.uid }, L.corp(L.text('Corp derezzes {card}', { card: L.card(q) }), L.card(p)))
      yield* g.emit('derez', q)
    } else yield* g.badPublicity(1)
  })

const betaBuildRule = cardRule('beta_build', function* (state: CardContext & { installed: Piece | null }): Flow {
  const { g, p } = state
  const q = state.installed ?? undefined
  if (q) q.marks['beta:' + p.uid] = 1
  yield* run(g, p)
}, { owns: child => child.choice === 'install-card' || child.install }, undefined, (state, event) => {
  if (event.kind === 'installed') state.installed = event.card
})

const chainReactionRule = cardRule('chain_reaction', function* ({ g }: { g: Game }): Flow {
    return yield* chainTarget({ g })
  }, child => child.trash)

const chainTarget = ask({ card: 'chain_reaction', choose: 'runner-card-to-trash' },
  ({ g }: { g: Game }) => g.pick(C, msg('Trash an installed Runner card'), g.rig, false, undefined, { purpose: 'trash' }),
  function* ({ g }, q): Flow {
    if (q) yield* g.trashMany([q], C)
  })

const betaProgram = searchAndInstall('beta_build', ({ g, p }: CardContext) => ({
  cards: g.runner.deck.filter(c => prog(c) && !c.card.subtypes.includes('virus')), discount: Infinity, source: p,
  prompt: msg('Install a non-virus program for free. It returns to the top of your stack after the run.'),
}))
