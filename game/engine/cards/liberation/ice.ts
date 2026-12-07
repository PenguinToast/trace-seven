import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { choiceLabel, lycianKinds, lycianSets } from '../../gameplayMessages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { risk } from '../../encounterData.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece, RezPayment, Run, Site } from '../../api.ts'
import {
  adv,
  attacked,
  chain,
  click,
  core,
  defenses,
  eSub,
  grantSub,
  eligible,
  end,
  expend,
  gain,
  is,
  loss,
  mayDraw,
  net,
  oncePass,
  payOr,
  spendOr,
  tag,
  threat,
  trash,
  trashHandFor,
  trashNonSpecialist,
  upAll,
  when,
} from '../shared/ice.ts'

const liability: Definition['additionalRezCost'] = function* (g, p) {
  if (!g.runner.tags) return { kind: 'bad-publicity' }
  return yield* follow(g.choose(
      'corp',
      cardName(p.card.title),
      [
        { value: 'publicity', ...labeled(msg('Take 1 bad publicity')) },
        { value: 'tag', ...labeled(msg('Remove 1 tag')) },
      ],
      p,
    ), onLiability, {})
}

const onLiability = after('liability', 'rezCost', function* (_: object, answer: number): Flow<RezPayment> {
  return { kind: answer === 1 ? 'remove-tag' : 'bad-publicity' }
})

const trashForEnd = trashHandFor(msg('Trash a card from HQ to end the run'), end)

const attini = payOr(2, 'Suffer 1 net damage', net(1))

const sorocaban = (type: string): Effect =>
  risk({ trash: true }, function* (g, p) {
    if (g.run?.boosts['spent:' + p.uid]) return
    return yield* follow(g.pick('corp', msg('Trash one installed {0}', msg(type)), eligible(g, type), false, p, { purpose: 'trash' }), liberationIceSorocabanAfterPick, { g, p })
  })

const multi = (t: string, fx: Effect) => when((g, p) => g.subtype(p, t), fx)

export const iceCards: Record<string, Definition> = {
  ablative_barrier: {
    rez: when(
      (g, p) => attacked(g, p) && threat(g) >= 3,
      function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Install a non-agenda card'),
          [...g.corp.hand, ...g.corp.discard].filter((t) => !is(t, 'agenda') && g.canInstall(t)),
          true,
          p,
          { installDiscount: 0 },
        ), ablativeBarrierRezAfterPick, { g, p })
      },
    ),
    subs: [end],
  },
  jaguarundi: {
    demandsRunnerClicks: g => threat(g) >= 4,
    when: { encounter: g => threat(g) >= 4 },
    encounter: spendOr('Take 1 tag', tag()),
    subs: [tag(), when((g) => g.runner.tags > 0, core())],
  },
  m_i_c: {
    demandsRunnerClicks: () => true,
    smartStop: ({ game, window }) => {
      // Demand a click after the Runner spends on a break and before other subs resolve.
      return (
        window === 'approach-server' || (window === 'encounter-ice' && !!game.run?.subs.some((s) => s.broken))
      )
    },

    abilities: (g, p, side) =>
      side === 'corp' && attacked(g, p)
        ? [
            {
              kind: 'ability',
              card: p.uid,
              ...labeled(msg('Trash M.I.C. to demand a click')),
              exec: function* () {
                return yield* follow(g.trash(p), mICAbilitiesExecAfterTrash, { g, p })
              },
            },
          ]
        : [],
    subs: [click, click, end],
  },
  attini: { blocksSubSpending: g => threat(g) >= 3, subs: [attini, attini, attini] },
  phoneutria: {
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(when((g) => g.runner.hand.length >= 4, tag())) },
    subs: [net(1), net(1)],
  },
  tatu_bola: {
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Swap Tatu-Bola with ice from HQ to gain 4₡?'),
          g.corp.hand.filter((t) => is(t, 'ice')),
          true,
          p,
          { verb: 'Swap in', declineLabel: 'Keep Tatu-Bola',
            hint: msg('Tatu-Bola returns to HQ. The new ice goes in its place, unrezzed, at no cost.') },
        ), tatuBolaOnPassIceAfterPick, { g, p })
      }),
    },
    subs: [end],
  },
  starlit_knight: {
    when: { encounter: g => threat(g) >= 4 },
    encounter: function* (g, p) {
      for (let i = 0; i < g.runner.tags; i++) grantSub(g, p, eSub)
    },
    subs: [tag(), tag()],
  },
  virtual_service_agent: {
    ai: { runTag: 'passWithoutDecoder' },
    when: {
      passIce: (g, p, t) => p === t && g.run?.ice === p && !!g.run.subs.length &&
        !is(g.run.subs.find(s => s.native)?.by, 'decoder'),
    },
    on: { passIce: tag() },
    subs: [loss(1)],
  },
  tree_line: {
    ...expend(function* (g, p) {
      return yield* follow(g.pick('corp', msg('Place 3 advancements on ice'), defenses(g), false, p, { purpose: 'advance' }), treeLineAfterPick, { g, p })
    }),
    advanceable: true,
    strength: (g, p) => adv(p),
    subs: [chain(gain(1), end)],
  },
  valentao: {
    additionalRezCost: liability,
    subs: [gain(2), loss(2), when((g) => g.corp.credits > g.runner.credits, end)],
  },
  lycian_multi_munition: {
    demandsRunnerClicks: (g, p) => g.subtype(p, 'code gate'),
    rezMarkPrefix: 'gained:',
    choice: (_g, p) => {
      const types = lycianKinds.filter(t => p.marks['gained:' + t])
      if (types.length) return { value: joinMessages(types.map(t => msg(t)), ' + '), effect: msg('Gains these subtypes until derezzed.') }
    },
    rez: function* (g, p) {
      return yield* follow(g.choose(
            'corp',
            msg('Choose ice subtypes'),
            lycianSets.map(types => ({
              value: types.toSorted().join('/'), ...choiceLabel({ kind: 'iceTypes', types }),
            })),
            p,
          ), lycianMultiMunitionRezAfterChoose, { g, p })
    },
    on: {
      turnEnd: function* (g, p) {
        p.rezzed = false
        yield* g.emit('derez', p)
      },
    },
    subs: [
      multi('code gate', chain(click, loss(1))),
      multi('sentry', trash('program')),
      multi('barrier', chain(gain(1), end)),
    ],
  },
  sorocaban_blade: { subs: ['resource', 'hardware', 'program'].map(sorocaban) },
  boto: { strength: (g) => (threat(g) >= 4 ? 2 : 0), subs: [net(2), trashForEnd, trashForEnd] },
  cloud_eater: {
    when: { encounterEnd: (g, p, t) => p === t },

    rez: orderAs('fixed', function* (g, p) {
      p.marks.rez = g.serial
    }),
    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.marks.rez !== g.serial) return
        return yield* follow(g.choose(
          'runner',
          cardName(p.card.title),
          [
            { value: 'trash', ...labeled(msg('Let the Corp trash a card')) },
            { value: 'tags', ...labeled(msg('Take 2 tags')), subEffect: { tag: true } },
            { value: 'net', ...labeled(msg('Suffer 3 net damage')), subEffect: { damage: 3 } },
          ],
          p,
          'mode',
        ), cloudEaterOnEncounterEndAfterChoose, { g, p })
      }),
    },
    subs: [trash(), tag(2), net(3)],
  },
  tributary: {
    turnLimits: [turnLimit('Move ice', g => g.flags.runs)],
    when: { runStart: (g, p) => g.flags.runs === 1 },
    on: {
      runStart: function* (g, p) {
        const r = g.run!
        const a = g.servers.find((s) => s.id === p.server)!,
          b = g.servers.find((s) => s.id === r.server)!
        return yield* follow(g.yes('corp', {
          prompt: msg('Make Tributary the first ice the Runner approaches on {0}?', serverName(b.label)),
          yes: a === b ? msg('Move outermost') : msg('Move to {0}', serverName(b.label)), no: msg('Leave in place'),
        }, p), tributaryOnRunStartAfterYes, { p, a, b, r })
      },
    },
    subs: [
      chain(mayDraw(), function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Install ice protecting another server'),
          g.corp.hand.filter((t) => is(t, 'ice')),
          true,
          p,
          { installDiscount: Infinity },
        ), tributarySubsAfterPick, { g, p })
      }),
      upAll(2),
    ],
  },
  capacitor: {
    strength: (g) => (g.runner.tags ? 2 : 0),
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('corp', g.runner.tags)
      }),
      end,
    ],
  },
  piranhas: {
    additionalRezCost: liability,
    subs: [mayDraw(), net(1), when((g) => g.corp.hand.length > g.runner.hand.length, end)],
  },
  seraph: {
    encounter: function* (g, p) {
      return yield* follow(g.choose(
        'runner',
        cardName(p.card.title),
        [
          { value: 'credits', ...labeled(msg('Lose 3 credits')) },
          { value: 'net', ...labeled(msg('Suffer 2 net damage')), subEffect: { damage: 2 } },
          { value: 'tag', ...labeled(msg('Take 1 tag')), subEffect: { tag: true } },
        ],
        p,
        'mode',
      ), seraphEncounterAfterChoose, { g, p })
    },
    subs: [loss(3), net(2), tag()],
  },
  descent: {
    ...expend(function* (g, p) {
      return yield* follow(g.draw('corp', 1), descentAfterDraw, { g, p })
    }),
    on: {
      turnStart: orderAs(g => g.active === 'corp' ? undefined : 'inert', function* (g, p) {
        if (g.active === 'corp') return yield* follow(g.yes('corp', msg('Add Descent to HQ?'), p), descentReturn, { g, p })
      }),
    },
    subs: [end],
  },
  hammer: {
    maxPrintedBreak: (g, p, t) =>
      is(t, 'killer')
        ? Infinity
        : 1 + g.run!.subs.filter((s) => s.native && s.broken && is(s.by, 'killer')).length,
    subs: [tag(), trash('', false, (q) => is(q, 'resource') || is(q, 'hardware')), trashNonSpecialist],
  },
  logjam: {
    advanceable: true,
    strength: (g, p) => adv(p),
    rez: orderAs('fixed', function* (g, p) {
      const types = new Set(g.corp.discard.filter((q) => q.faceup).map((q) => q.card.type))
      g.placeAdvancement(p, 1 + types.size, p)
    }),
    subs: [chain(gain(2), end), end, end],
  },
}

const liberationIceSorocabanAfterPick = after('liberation-ice', 'sorocaban-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      if (g.run) g.run.boosts['spent:' + p.uid] = 1
      yield* g.trash(q)
    }
  })

const ablativeBarrierRezAfterPick = after('ablative_barrier', 'rez-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (!q) return
    const sites = g.destinations(q).filter((s) => s.id !== p.server)
    if (sites.length) return yield* follow(g.installDestination(q, msg('Choose another server'), sites), installElsewhere, { g, q })
  })

const mICAbilitiesExecAfterTrash = after('m_i_c', 'abilities-exec-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* spendOr('End the run', end)(g, p)
  })

const tatuBolaOnPassIceAfterPick = after('tatu_bola', 'on-pass-ice-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (!q) return
    return yield* follow(g.swapCorpCard(p, q, 'hq'), tatuBolaOnPassIceAfterSwapCorpCard, { g })
  })

const treeLineAfterPick = after('tree_line', 'after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.placeAdvancement(q, 3, p)
  })

const lycianMultiMunitionRezAfterChoose = after('lycian_multi_munition', 'rez-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    const types =
      lycianSets[
        answer
      ]
    g.log(L.line('corp', 'ice', L.text('{card} gains {types}', { card: L.card(p.card.title), types: L.join(types.map(type => L.msg(type)), ', ') })))
    for (const name of lycianKinds) p.marks['gained:' + name] = Number(types.includes(name))
  })

const cloudEaterOnEncounterEndAfterChoose = after('cloud_eater', 'on-encounter-end-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, n: number): Flow {
    if (n === 0) yield* trash()(g, p)
    else if (n === 1) yield* g.tag(2, true, p)
    else yield* g.damage(3, 'net', p, true)
  })

const tributaryOnRunStartAfterYes = after('tributary', 'on-run-start-after-yes',
  function* ({ p, a, b, r }: { p: Piece; a: Site; b: Site; r: Run }, answer: boolean): Flow {
    if (!answer) return
    a.ice.splice(a.ice.indexOf(p), 1)
    b.ice.push(p)
    p.server = b.id
    r.position = b.ice.length
  })

const tributarySubsAfterPick = after('tributary', 'subs-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (!q) return
    const sites = g.destinations(q).filter((s) => s.id !== p.server)
    if (sites.length) return yield* follow(g.installDestination(q, msg('Choose another server'), sites, Infinity), installElsewhere, { g, q, discount: Infinity })
  })

const seraphEncounterAfterChoose = after('seraph', 'encounter-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, n: number): Flow {
    if (n === 0) yield* loss(3)(g, p)
    else if (n === 1) yield* g.damage(2, 'net', p, true)
    else yield* g.tag(1, true, p)
  })

const descentAfterDraw = after('descent', 'after-draw',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* descentAgenda({ g, p, moved: 0 })
  })

const installElsewhere = after('liberation-ice', 'installElsewhere', function* (
  { g, q, discount }: { g: Game; q: Piece; discount?: number }, server: string,
): Flow {
  return yield* g.install(q, server, discount)
})

const descentReturn = after('descent', 'returnToHQ', function* ({ g, p }: { g: Game; p: Piece }, accepted: boolean): Flow {
  if (accepted) return yield* g.uninstall(p, 'hand')
})

type Descent = { g: Game; p: Piece; moved: number }
function* descentAgenda(data: Descent): Flow {
  const { g, p } = data
  const choice = g.pick(
    'corp', msg('Reveal an agenda to shuffle into R&D'),
    [...g.corp.hand, ...g.corp.discard].filter((t) => is(t, 'agenda')), true, p, { purpose: 'recycle' },
  )
  return yield* follow(choice, descentReveal, data)
}

const descentReveal = after('descent', 'recycle', function* (data: Descent, q?: Piece): Flow {
  const { g } = data
  if (q) {
    g.revealCards('corp', [q], { hideOrigin: true })
    g.move(q, 'deck', 'corp', 'shuffle')
    if (++data.moved < 2) return yield* descentAgenda(data)
  }
  if (data.moved) g.shuffle('corp')
})

const tatuBolaOnPassIceAfterSwapCorpCard = after('tatu_bola', 'on-pass-ice-after-swap-corp-card',
  function* ({ g }: { g: Game }): Flow {
    g.gain('corp', 4)
  })
