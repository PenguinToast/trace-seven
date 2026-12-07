import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { after, follow, resolved } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { english, labeled, msg, type Message } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import { C, R, actionChange, advance, arrangeRD, defended, hasTag, ice, install } from '../shared/events.ts'

export const operationCards: Record<string, Definition> = {
  caveat_emptor: {
    play: function* (g, p) {
      return yield* follow(g.choose(
        C,
        msg('Adjust the Runner’s next turn'),
        [
          { value: 'lose-click', ...labeled(msg('Gain 6₡ · Runner gets 1 fewer click')) },
          { value: 'gain-click', ...labeled(msg('Gain 10₡ · Runner gets 1 extra click')) },
        ],
        p,
      ), caveatEmptorPlayAfterChooseMore, { g, p })
    },
  },
  realloc: {
    play: function* (g, p) {
      return yield* follow(selectCards(
        g,
        C,
        msg('Choose 2 pieces of ice to derez'),
        g.installed(C).filter((c) => ice(c) && c.rezzed),
        2,
        {
          verb: 'Derez', purpose: 'derez',
          gain: 'printedCost',
          hint: msg('Gain the printed rez cost of each in credits.'),
        },
      ), reallocPlayAfterSelectCardsTargets, { g, p })
    },
  },
  retirement_plan: {
    play: function* (g) {
      yield* install(
        g,
        C,
        g.corp.discard.filter((c) => c.card.type !== 'upgrade'),
        0,
        false,
      )
    },
  },
  cultivate: {
    play: function* (g) {
      const list = g.corp.deck.slice(0, 5)
      if (!list.length) return
      g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(list.map((q) => q.card.title))), C)
      return yield* follow(g.pick(C, msg('Trash a card from R&D'), list, false, undefined, {
        purpose: 'trash', fromTop: list, steps: cultivateSteps(list),
      }), cultivatePlayAfterPickDiscarded, { g, list })
    },
  },
  unleash: {
    canPlay: hasTag,
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g) {
      return yield* follow(g.pick(
        C,
        msg('Rez a piece of ice for free'),
        g.installed(C).filter((t) => ice(t) && !t.rezzed),
      ), unleashPlayAfterPick, { g })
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
      return yield* follow(g.choose(
          R,
          msg('Choose what the Corp gets to do'),
          [
            { value: 'publicity', ...labeled(msg('Remove {0} bad publicity', Math.min(g.corp.badPub, 2))) },
            { value: 'shuffle', ...labeled(msg(g.rig.length ? 'Corp picks 1 installed card to shuffle into your stack' : 'Shuffle into stack · nothing installed')) },
          ],
          p,
        ), scapegoatPlayAfterChoose, { g })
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
      return yield* follow(g.pick(
        C,
        msg('Install and rez ice from Archives'),
        g.corp.discard.filter(ice),
        false,
        undefined,
        { purpose: 'install' },
      ), reanimationProtocolPlayAfterPick, { g })
    },
  },
  vulture_fund: {
    play: function* (g, p) {
      g.gain(C, 14)
      return yield* follow(g.badPublicity(1), vultureFundPlayAfterBadPublicity, { g, p })
    },
  },
}

const caveatEmptorPlayAfterChooseMore = after('caveat_emptor', 'play-after-choose-more',
  function* ({ g, p }: { g: Game; p: Piece }, more: number): Flow {
    return yield* follow(g.gainFrom(p, more ? 10 : 6), caveatEmptorPlayAfterGainFrom, { g, p, more })
  })

type Realloc = { g: Game; p: Piece; remaining: Piece[] }

const reallocPlayAfterSelectCardsTargets = after('realloc', 'select-ice',
  ({ g, p }: { g: Game; p: Piece }, remaining: Piece[]) => derezNext({ g, p, remaining }))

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
function cultivateSteps(list: Piece[], trashed?: string, added?: string) {
  const step = (zoneMessage: Message, taskMessage: Message, id?: string) => ({
    zone: english(zoneMessage), zoneMessage, task: english(taskMessage), taskMessage, id,
  })
  return [
    step(msg('Archives'), msg('Trash {0}', 1), trashed),
    step(msg('HQ'), msg('Add 1'), added),
    step(msg('R&D'), msg('Order {0}', list.length - 2)),
  ].slice(0, list.length)
}

const cultivatePlayAfterPickDiscarded = after('cultivate', 'play-after-pick-discarded',
  function* ({ g, list }: Cultivate, discarded: Piece | undefined): Flow {
    return yield* follow(discarded ? g.trash(discarded) : resolved(), cultivatePlayAfterTrash, { g, list, discarded })
  })

const unleashPlayAfterPick = after('unleash', 'play-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (!q) return
    return yield* follow(g.rez(q, Infinity), unleashPlayAfterRez, { g, q })
  })

const scapegoatPlayAfterChoose = after('scapegoat', 'play-after-choose',
  function* ({ g }: { g: Game }, answer: number): Flow {
    if (
      !(answer)
    )
      yield* g.badPublicity(-2)
    else {
      return yield* follow(g.pick(C, msg('Shuffle a Runner card into the stack'), g.rig, false, undefined, { verb: 'Shuffle in' }), scapegoatPlayAfterPick, { g })
    }
  })

const reanimationProtocolPlayAfterPick = after('reanimation_protocol', 'play-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (!q) return
    return yield* follow(g.installAndRez(q, 10), reanimationProtocolPlayAfterInstallAndRez, { g, q })
  })

const vultureFundPlayAfterBadPublicity = after('vulture_fund', 'play-after-bad-publicity',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.emit('agendaOpCredit', p)
  })

const caveatEmptorPlayAfterGainFrom = after('caveat_emptor', 'play-after-gain-from',
  function* ({ g, p, more }: { g: Game; p: Piece; more: number }): Flow {
    actionChange(g, p, more ? 1 : -1)
  })

const cultivatePlayAfterTrash = after('cultivate', 'play-after-trash',
  function* ({ g, list, discarded }: Cultivate): Flow {
    const rest = list.filter(t => t.zone === 'deck')
    return yield* follow(g.pick(C, msg('Add a card to HQ'), rest, false, undefined, {
      fromTop: rest, verb: 'To HQ', steps: cultivateSteps(list, discarded?.id),
    }), cultivatePlayAfterPick, { g, list, discarded })
  })

const unleashPlayAfterRez = after('unleash', 'play-after-rez',
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    const subs = g.subs(q)
    if (q.rezzed && subs.length) {
      return yield* follow(g.choose(
        C,
        msg('Resolve one subroutine?'),
        [
          ...subs.map((s, i) => ({ value: i, mode: i, ...labeled(msg(s.label)), subEffect: s.effect.subEffect })),
          { value: 'decline', ...labeled(msg('Decline')), mode: 'decline' },
        ],
        q, 'fireSub',
      ), unleashPlayAfterChoose, { g, q, count: subs.length })
    }
  })

const scapegoatPlayAfterPick = after('scapegoat', 'play-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) {
      return yield* follow(g.uninstall(q, 'deck'), scapegoatPlayAfterUninstall, { g })
    }
  })

const reanimationProtocolPlayAfterInstallAndRez = after('reanimation_protocol', 'play-after-install-and-rez',
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    if (q.rezzed && !q.card.subtypes.includes('liability')) yield* g.badPublicity(1)
  })

const cultivatePlayAfterPick = after('cultivate', 'play-after-pick',
  function* ({ g, list, discarded }: Cultivate, q: Piece | undefined): Flow {
    if (q) g.move(q, 'hand')
    return yield* follow(arrangeRD(g, C, list.filter(t => t.zone === 'deck'), undefined, 'pickLast',
      { steps: cultivateSteps(list, discarded?.id, q?.id) }), cultivatePlayAfterArrangeRdOrder, { g })
  })

const unleashPlayAfterChoose = after('unleash', 'play-after-choose',
  function* ({ g, q, count }: { g: Game; q: Piece; count: number }, i: number): Flow {
    if (i >= count) return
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
