import { ask, after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { duringRun, optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  canAdvance,
  identityAbility,
  first,
  flip,
  increase,
  install,
  look,
  own,
  stamp,
  topInstall,
  trigger,
  type,
} from '../shared/characters.ts'
import * as corpTiming from '../shared/corpTiming.ts'

const bioroids = (g: Game) =>
  g.installed(C).filter((t) => t.rezzed && type(t, 'bioroid') && t.server === g.run?.server)

const gainPower = orderAs('fixed', function* (g, p) {
  increase(p)
})

const cloneFilter = { look: 3, keep: 2 }

function untaianOrder(g: Game) {
  if (g.corp.hand.length > 3 || !g.corp.credits || !g.installed(C).some(t => !t.rezzed)) return 'unavailable'
  return 'assignment'
}

const canFlipDewi = (g: Game, back: number) =>
  back ? g.memory() < g.maxMemory() : g.memory() === g.maxMemory()

export const identityCards: Record<string, Definition> = {
  ryo_phoenix_ono_out_of_the_ashes: first(
    'Credit and HQ trash',
    'success',
    function* (g, p) {
      g.gain(R, 1)
      return yield* ryoTrashCardTarget({ g, p })
    },
    (g) => !!g.run!.flags.resolved,
  ),
  topan_ormas_leader: {
    when: { install: (_g, _p, t) => !!t?.marks.topan },
    on: {
      install: function* (g, p) {
        yield* g.damage(1, 'meat', p)
      },
    },
    ...identityAbility(
      'topan_ormas_leader',
      { caption: 'Install · suffer 1 meat', clickCost: 1, oncePerTurn: true },
      'Install · save 2 credits, suffer 1 meat damage',
      function* (g, p) {
        return yield* topanInstallTarget({ g, p })
      },
      (g) => g.runner.hand.some((t) => g.canInstall(t, 2)),
    ),
  },
  barry_baz_wong_tri_maf_veteran: trigger(
    'rez',
    optionalWhen(g => !!g.runner.hand.length, install('barry_baz_wong_tri_maf_veteran', (g, c) => type(c, 'resource') || type(c, 'hardware'))),
    (g, p, t) => type(t, 'ice'),
  ),
  muslihat_multifarious_marketeer: {
    readsStackAtTurnStart: () => true,
    ...trigger('turnStart', orderAs(g => g.runner.deck.length ? 'soloChoice' : 'noTargets', function* (g, p) {
      const q = g.runner.deck[0]
      if (!q) return
      look(g, p, [q])
      if (type(q, 'icebreaker') || (type(q, 'run') && type(q, 'event')))
        return yield* muslihatRevealConfirm({ g, q })
    })),
  },
  dewi_subrotoputri_pedagogical_dhalang: trigger('success', orderAs(
    (g, p) => canFlipDewi(g, p.marks.face) ? undefined : 'noTargets',
    function* (g, p) {
      const back = p.marks.face
      if (canFlipDewi(g, back))
        return yield* dewiFlipConfirm({ g, p })
    },
  )),
  magdalene_keino_chemutai_cryptarchitect: trigger('discard', function* (g, p) {
    return yield* magdaleneInstallTarget({ g, p })
  }),
  leo_construction_labor_solutions: {
    smartStop: corpTiming.endRunWindow,

    ...identityAbility(
      'leo_construction_labor_solutions',
      { caption: 'Trash bioroid · end run', clickCost: 0, oncePerTurn: true },
      'Trash a bioroid · end the run',
      function* (g, p) {
        return yield* leoTrashBioroidTarget({ g, p })
      },
      (g) => duringRun(g) && !!bioroids(g).length,
    ),
  },
  poetri_luxury_brands_all_the_rage: {
    on: {
      score: optionalWhen(g => !!g.corp.deck.length, topInstall(false)),
      steal: optionalWhen(g => !!g.corp.hand.length, install('poetri_luxury_brands_all_the_rage', (g, t) => !type(t, 'agenda'))),
    },
  },
  au_co_the_gold_standard_in_clones: {
    ai: { optionalStartFilter: cloneFilter },
    oncePerTrash: true,
    when: {
      damage: (g) => !!g.flags.damageByCorp,
      trash: (g, p, t) => t?.owner === C && !!t.marks.fromHand && !!t.marks.byCorp,
      turnStart: own,
    },
    on: {
      damage: gainPower,
      trash: gainPower,
      turnStart: optionalWhen((_g, p) => p.counters.power >= 2, function* (g, p) {
        return yield* auCoSpendPowerConfirm({ g, p })
      }),
    },
  },
  pt_untaian_lifes_building_blocks: trigger('turnEnd', orderAs(untaianOrder, function* (g, p) {
    if (g.corp.hand.length > 3 || !g.corp.credits) return
    return yield* untaianPayTarget({ g, p })
  })),
  nebula_talent_management_making_stars: {
    turnLimits: [turnLimit('Operation click', g => g.flags['played:operation'], (_g, p) => p.marks.face)],
    when: {
      actionEnd: (g, p) => own(g, p) && !p.marks.face && !!g.flags['played:operation'],
      played: (g, p, t) => !!p.marks.face && type(t, 'operation') && g.flags['played:operation'] === 1,
      success: (g, p) => !!p.marks.face && ['hq', 'rd'].includes(g.run!.server),
    },
    on: {
      actionEnd: function* (g, p) {
        g.gain(C, 1)
        flip(g, p)
      },
      played: orderAs('fixed', function* (g, p) {
        g.changeClicks('corp', 1, p)
      }),
      success: function* (g, p) {
        flip(g, p)
      },
    },
  },
  synapse_global_faster_than_thought: {
    turnLimits: [turnLimit('Free install', g => g.flags.removedTags)],
    ...trigger(
      'removeTag',
      optionalWhen(g => !!g.corp.hand.length, function* (g, p) {
        return yield* synapseInstallTarget({ g, p })
      }),
      (g) => g.flags.removedTags === 1,
    ),
    ...identityAbility(
      'synapse_global_faster_than_thought',
      { caption: 'Remove 1 tag · +2₡', clickCost: 1 },
      'Remove a tag · gain 2 credits',
      function* (g, p) {
        return yield* follow(g.removeTags(1, p), synapseGainCredits, { g })
      },
      (g) => !!g.runner.tags,
    ),
  },
  bangun_when_disaster_strikes: {
    when: {
      install: (g, p, t) => type(t, 'agenda'),
      access: (g, p, t) => t?.zone === 'installed' && t.faceup && type(t, 'agenda'),
    },
    on: {
      install: function* (g, p, t) {
        if (t) return yield* bangunFaceupConfirm({ g, t })
      },
      access: function* (g, p) {
        return yield* follow(g.damage(2, 'meat', p), bangunGiveTag, { g })
      },
    },
  },
  the_zwicky_group_invisible_hands: {
    couldReact: { agendaOpCredit: g => !g.flags.agendaOpCredit },
    ...trigger(
      'agendaOpCredit',
      function* (g, p) {
        stamp(g, p)
        return yield* zwickyDrawConfirm({ g, p })
      },
      g => g.flags.agendaOpCredit === 1,
      turnLimit('Bonus draw', g => g.flags.agendaOpCredit),
    ),
  },
}

const ryoTrashCardTarget = ask('ryo_phoenix_ono_out_of_the_ashes', 'target-trash-card',
  ({ g, p }: CardContext) => g.pick(C, msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) yield* g.trashMany([t], C)
  })

const topanInstallTarget = ask('topan_ormas_leader', 'target-install',
  ({ g, p }: CardContext) => g.pick(
    R,
    msg('Install with a discount of 2'),
    g.runner.hand.filter((t) => g.canInstall(t, 2)),
    false,
    p,
    { installDiscount: 2 },
  ),
  function* ({ g }, answer): Flow {
    const c = answer!
    c.marks.topan = 1
    return yield* follow(g.install(c, undefined, 2), topanClearDiscount, { c })
  })

const magdaleneInstallTarget = ask('magdalene_keino_chemutai_cryptarchitect', 'target-install',
  ({ g, p }: CardContext) => {
    const list = g.runner.discard.filter((c) => c.marks.discarded === g.serial && ['hardware', 'program'].includes(c.card.type) && g.canInstall(c))
    return g.pick(R, msg('Install a discarded card?'), list, true, p, { installDiscount: 0 })
  },
  function* ({ g }, q): Flow {
    if (q) yield* g.install(q)
  })

const leoTrashBioroidTarget = ask('leo_construction_labor_solutions', 'target-trash-bioroid',
  ({ g, p }: CardContext) => g.pick(C, msg('Choose a bioroid to trash'), bioroids(g), false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) return yield* follow(g.trash(t), leoEndRun, { g })
  })

const auCoSpendPowerConfirm = ask('au_co_the_gold_standard_in_clones', 'confirm-spend-power',
  ({ g, p }: CardContext) => g.yes(C, msg('Spend 2 power to look at the top 3 cards of R&D?'), p, 'draw'),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      increase(p, 'power', -2)
      g.log(L.corp(L.text('Corp spends {counter} to look at {server}', { counter: L.counter(2, 'power'), server: L.msg('R&D') }), L.card(p.card.title)))
      const top = g.corp.deck.slice(0, cloneFilter.look)
      look(g, p, top)
      return yield* auCoTrashCardTarget({ g, p })
    }
  })

const untaianPayTarget = ask('pt_untaian_lifes_building_blocks', 'target-pay',
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Pay 1 to place an advancement?'),
    g.installed(C).filter((c) => !c.rezzed && canAdvance(c)),
    true,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, t): Flow {
    if (t) return yield* follow(g.fund(C, 1), untaianAdvance, { g, p, t })
  })

const synapseInstallTarget = ask('synapse_global_faster_than_thought', 'target-install',
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Reveal and install from HQ for free?'),
    g.corp.hand.filter((t) => g.canInstall(t, Infinity)),
    true,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g }, c): Flow {
    if (c) {
      g.revealCards('corp', [c])
      yield* g.install(c, undefined, Infinity)
    }
  })

const synapseGainCredits = after('synapse_global_faster_than_thought', 'gain-credits',
  function* ({ g }: { g: Game }): Flow {
    g.gain(C, 2)
  })

const bangunGiveTag = after('bangun_when_disaster_strikes', 'give-tag',
  function* ({ g }: { g: Game }): Flow {
    yield* g.tag(1)
  })

const zwickyDrawConfirm = ask('the_zwicky_group_invisible_hands', 'confirm-draw',
  ({ g, p }: CardContext) => g.yes(C, msg('Draw {0} card?', 1), p, 'draw'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw(C, 1)
  })

const topanClearDiscount = after('topan_ormas_leader', 'clear-discount',
  function* ({ c }: { c: Piece }): Flow {
    delete c.marks.topan
  })

const leoEndRun = after('leo_construction_labor_solutions', 'end-run',
  function* ({ g }: { g: Game }): Flow {
    g.endRun()
  })

const auCoTrashCardTarget = ask('au_co_the_gold_standard_in_clones', 'target-trash-card',
  ({ g, p }: CardContext) => {
    const top = g.corp.deck.slice(0, cloneFilter.look)
    return g.pick(C, msg('Trash 1 and add the rest to HQ'), top, false, p, { purpose: 'trash', fromTop: top })
  },
  function* ({ g }, t): Flow {
    const top = g.corp.deck.slice(0, cloneFilter.look)
    if (t) {
      g.log(L.corp(L.text('Corp trashes card {n} from the top of {server}', { n: top.indexOf(t) + 1, server: L.msg('R&D') })))
      return yield* follow(g.trash(t), auCoDraw, { g, cards: top.filter(c => c !== t) })
    }
    for (const c of top) g.move(c, 'hand')
  })

const untaianAdvance = after('pt_untaian_lifes_building_blocks', 'advance',
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }): Flow {
    g.placeAdvancement(t, 1, p)
  })

const muslihatRevealConfirm = ask('muslihat_multifarious_marketeer', 'confirm-reveal-card',
  ({ g, q }: { g: Game; q: Piece }) => g.yes(R, msg('Reveal {0} and add it to your grip?', cardName(q.card.title)), q),
  function* ({ g, q }, reveal): Flow {
    if (!reveal) return
    g.revealCards(R, [q], { capitalized: true })
    g.move(q, 'hand')
  })

const dewiFlipConfirm = ask('dewi_subrotoputri_pedagogical_dhalang', 'confirm-flip-identity',
  ({ g, p }: CardContext) => g.yes(R, p.marks.face ? msg('Flip Dewi and draw a card?') : msg('Flip Dewi and gain a credit?'), p),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    const draw = p.marks.face
    flip(g, p)
    if (draw) yield* g.draw(R, 1)
    else g.gain(R, 1)
  })

const bangunFaceupConfirm = ask('bangun_when_disaster_strikes', 'confirm-install-faceup',
  ({ g, t }: { g: Game; t: Piece }) => g.yes(C, msg('Install {0} faceup?', cardName(t.card.title)), t),
  function* ({ g, t }, faceup): Flow {
    if (!faceup) return
    t.faceup = true
    g.disclose()
    g.log(L.event(L.msg('Faceup'), L.card(t.card.title)))
  })

const auCoDraw = after('au_co_the_gold_standard_in_clones', 'take-remaining-cards',
  function* ({ g, cards }: { g: Game; cards: Piece[] }): Flow {
    for (const c of cards) g.move(c, 'hand')
  })
