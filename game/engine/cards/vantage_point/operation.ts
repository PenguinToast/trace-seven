import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, after, follow, resolved } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import { C, R, actionChange, advance, arrangeRD, defended, hasTag, ice, defineInstall, cultivateSteps } from '../shared/events.ts'

export const operationCards: Record<string, Definition> = {
  caveat_emptor: {
    play: function* (g, p) {
      return yield* caveatEmptorPlayChoice({ g, p })
    },
  },
  realloc: {
    play: function* (g, p) {
      return yield* reallocIce({ g, p })
    },
  },
  retirement_plan: {
    play: function* (g) {
      yield* retirementInstall({ g })
    },
  },
  cultivate: {
    play: function* (g) {
      const list = g.corp.deck.slice(0, 5)
      if (!list.length) return
      g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(list.map((q) => q.card.title))), C)
      return yield* cultivatePlayTarget({ g, list })
    },
  },
  unleash: {
    canPlay: hasTag,
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g) {
      return yield* unleashPlayTarget({ g })
    },
  },
  flood_the_market: {
    ai: { protectedRemotePayoff: 'advancement' },
    play: function* (g, p) {
      yield* advance(defended(g))(g, p)
    },
  },
  scapegoat: {
    play: function* (g, p) {
      return yield* scapegoatPlayChoice({ g, p })
    },
  },
  myoshu: {
    ai: { scoreAsAgenda: 2 },
    canPlay: (g) => !!g.flags.scoredOlder,
    play: function* (g, p) {
      g.addToScore(p)
    },
    mod: { points: (_g, p, t) => (t === p ? 2 : 0) },
  },
  reanimation_protocol: {
    play: function* (g) {
      return yield* reanimationProtocolPlayTarget({ g })
    },
  },
  vulture_fund: {
    play: function* (g, p) {
      g.gain(C, 14)
      return yield* follow(g.badPublicity(1), vultureFundPlayAfterBadPublicity, { g, p })
    },
  },
}

const caveatEmptorPlayChoice = ask('caveat_emptor', 'play-choice',
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('Adjust the Runner’s next turn'),
    [
      { value: 'lose-click', ...labeled(msg('Gain 6₡ · Runner gets 1 fewer click')) },
      { value: 'gain-click', ...labeled(msg('Gain 10₡ · Runner gets 1 extra click')) },
    ],
    p,
  ),
  function* ({ g, p }, more): Flow {
    return yield* follow(g.gainFrom(p, more ? 10 : 6), caveatEmptorPlayAfterGainFrom, { g, p, more })
  })

type Realloc = { g: Game; p: Piece; remaining: Piece[] }

const reallocIce = selectCards('realloc',
  ({ g, p }: CardContext) => ({
    side: C, pieces: g.installed(C).filter((c) => ice(c) && c.rezzed), count: 2,
    prompt: msg('Choose 2 pieces of ice to derez'),
    verb: 'Derez', purpose: 'derez',
    gain: 'printedCost',
    hint: msg('Gain the printed rez cost of each in credits.'),
  }),
  ({ g, p }: CardContext, remaining: Piece[]) => derezNext({ g, p, remaining }))

function* derezNext({ g, p, remaining }: Realloc): Flow {
  const [ice, ...rest] = remaining
  if (!ice) return
  return yield* follow(g.gainFrom(p, ice.card.cost ?? 0), reallocPaid, { g, p, ice, remaining: rest })
}

const reallocPaid = after('realloc', 'credits-gained', function* ({ ice, ...data }: Realloc & { ice: Piece }): Flow {
  ice.rezzed = false
  return yield* follow(data.g.emit('derez', ice), reallocDerezzed, data)
})
const reallocDerezzed = after('realloc', 'derezzed', derezNext)

type Cultivate = { g: Game; list: Piece[]; discarded?: Piece }
const cultivatePlayTarget = ask('cultivate', 'play-target',
  ({ g, list }: { g: Game; list: Piece[] }) => g.pick(C, msg('Trash a card from R&D'), list, false, undefined, {
    purpose: 'trash', fromTop: list, steps: cultivateSteps(list.length),
  }),
  function* ({ g, list }, discarded): Flow {
    return yield* follow(discarded ? g.trash(discarded) : resolved(), cultivatePlayAfterTrash, { g, list, discarded })
  })

const unleashPlayTarget = ask('unleash', 'play-target',
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Rez a piece of ice for free'),
    g.installed(C).filter((t) => ice(t) && !t.rezzed),
  ),
  function* ({ g }, q): Flow {
    if (!q) return
    return yield* follow(g.rez(q, Infinity), unleashPlayAfterRez, { g, q })
  })

const scapegoatPlayChoice = ask('scapegoat', 'play-choice',
  ({ g, p }: CardContext) => g.choose(
    R,
    msg('Choose what the Corp gets to do'),
    [
      { value: 'publicity', ...labeled(msg('Remove {0} bad publicity', Math.min(g.corp.badPub, 2))) },
      { value: 'shuffle', ...labeled(msg(g.rig.length ? 'Corp picks 1 installed card to shuffle into your stack' : 'Shuffle into stack · nothing installed')) },
    ],
    p,
  ),
  function* ({ g }, answer): Flow {
    if (
      !(answer)
    )
      yield* g.badPublicity(-2)
    else {
      return yield* scapegoatPlayTarget({ g })
    }
  })

const reanimationProtocolPlayTarget = ask('reanimation_protocol', 'play-target',
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Install and rez ice from Archives'),
    g.corp.discard.filter(ice),
    false,
    undefined,
    { purpose: 'install' },
  ),
  function* ({ g }, q): Flow {
    if (!q) return
    return yield* follow(g.installAndRez(q, 10), reanimationProtocolPlayAfterInstallAndRez, { g, q })
  })

const vultureFundPlayAfterBadPublicity = after('vulture_fund', 'play-after-bad-publicity',
  function* ({ g, p }: CardContext): Flow {
    yield* g.emit('agendaOpCredit', p)
  })

const caveatEmptorPlayAfterGainFrom = after('caveat_emptor', 'play-after-gain-from',
  function* ({ g, p, more }: { g: Game; p: Piece; more: number }): Flow {
    actionChange(g, p, more ? 1 : -1)
  })

const cultivatePlayAfterTrash = after('cultivate', 'play-after-trash',
  function* ({ g, list, discarded }: Cultivate): Flow {
    return yield* cultivatePlayTargetPrompt({ g, list, discarded })
  })

const unleashPlayAfterRez = after('unleash', 'play-after-rez',
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    const subs = g.subs(q)
    if (q.rezzed && subs.length) {
      return yield* unleashPlayChoice({ g, q })
    }
  })

const scapegoatPlayTarget = ask('scapegoat', 'play-target',
  ({ g }: { g: Game }) => g.pick(C, msg('Shuffle a Runner card into the stack'), g.rig, false, undefined, { verb: 'Shuffle in' }),
  function* ({ g }, q): Flow {
    if (q) {
      return yield* follow(g.uninstall(q, 'deck'), scapegoatPlayAfterUninstall, { g })
    }
  })

const reanimationProtocolPlayAfterInstallAndRez = after('reanimation_protocol', 'play-after-install-and-rez',
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    if (q.rezzed && !q.card.subtypes.includes('liability')) yield* g.badPublicity(1)
  })

const cultivatePlayTargetPrompt = ask('cultivate', 'add-to-hq',
  ({ g, list, discarded }: { g: Game; list: Piece[]; discarded: Piece | undefined }) => {
    const rest = list.filter(t => t.zone === 'deck')
    return g.pick(C, msg('Add a card to HQ'), rest, false, undefined, {
      fromTop: rest, verb: 'To HQ', steps: cultivateSteps(list.length, discarded?.id),
    })
  },
  function* ({ g, list, discarded }, q): Flow {
    if (q) g.move(q, 'hand')
    return yield* follow(arrangeRD(g, C, list.filter(t => t.zone === 'deck'), undefined, 'pickLast',
      { trashed: discarded?.id, added: q?.id }), cultivatePlayAfterArrangeRdOrder, { g })
  })

const unleashPlayChoice = ask('unleash', 'play-choice',
  ({ g, q }: { g: Game; q: Piece }) => g.choose(
    C,
    msg('Resolve one subroutine?'),
    [
      ...g.subs(q).map((s, i) => ({ value: i, mode: i, ...labeled(msg(s.label)), subEffect: s.effect.subEffect })),
      { value: 'decline', ...labeled(msg('Decline')), mode: 'decline' },
    ],
    q, 'fireSub',
  ),
  function* ({ g, q }, i): Flow {
    const sub = g.subs(q)[i]
    if (sub) return yield* g.fireSub(q, sub)
  })

const scapegoatPlayAfterUninstall = after('scapegoat', 'play-after-uninstall',
  function* ({ g }: { g: Game }): Flow {
    g.shuffle(R)
  })

const cultivatePlayAfterArrangeRdOrder = after('cultivate', 'play-after-arrange-rd-order',
  function* ({ g }: { g: Game }, order: Piece[]): Flow {
    for (const t of order.reverse()) g.move(t, 'deck')
  })

const retirementInstall = defineInstall('retirement_plan', C, ({ g }) => ({
  cards: g.corp.discard.filter(c => c.card.type !== 'upgrade'), optional: false,
}))
