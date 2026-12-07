import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { runChoice, turnChoice } from '../../persistentChoices.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { publicCard } from '../../projection.ts'
import {
  adv,
  advanceable,
  attacked,
  chain,
  click,
  core,
  counter,
  defenses,
  eSubs,
  eligible,
  end,
  gain,
  is,
  loss,
  mayDraw,
  net,
  selfTrash,
  spendOr,
  strengthen,
  tag,
  trash,
  trashHandFor,
  when,
} from '../shared/ice.ts'

const harmonic = (g: Game) => defenses(g).filter((q) => q.rezzed && g.subtype(q, 'harmonic'))

export const iceCards: Record<string, Definition> = {
  echo: {
    previewSubs: [end],
    printedSubs: [],

    on: {
      rez: orderAs((_g, _p, t) => is(t, 'harmonic') ? 'fixed' : 'inert', function* (g, p, t) {
        if (is(t, 'harmonic')) counter(p, 'power', 1)
      }),
    },
    subs: (g, p) => eSubs(p.counters.power ?? 0),
  },
  hakarl_1_0: {
    iceBreakCost: -1,
    rez: when(attacked, function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Derez a card to prevent bioroid click breaks'),
        g.installed('corp').filter((t) => t !== p && t.rezzed),
        true,
        p,
      ), hakarlDerez, { g, p })
    }),
    subs: [core(), end],
  },
  wave: {
    rez: when(attacked, function* (g, p) {
      return yield* follow(g.yes('corp', msg('Search R&D for ice?'), p), waveChooseCard, { g, p })
    }),
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('corp', harmonic(g).length)
      }),
    ],
  },
  anemone: {
    rez: when(attacked, trashHandFor(msg('Trash a card from HQ to do 2 net damage'), net(2))),
    subs: [net(1)],
  },
  bathynomus: { strength: (g, p) => (p.server === 'archives' ? 3 : 0), subs: [net(3)] },
  ivik: {
    cost: (g) => -defenses(g).filter((t) => t.rezzed && g.subtype(t, 'code gate')).length,
    subs: [net(2), end],
  },
  mestnichestvo: {
    advanceable: true,
    encounter: function* (g, p) {
      if (adv(p)) return yield* follow(g.yes('corp', msg('Remove 1 advancement to drain 3 credits?'), p),
        removeAdvancement, { g, p })
    },
    subs: [loss(3), end],
  },
  vasilisa: {
    encounter: function* (g, p) {
      if (g.money('corp') < 1) return
      return yield* follow(g.pick(
        'corp',
        msg('Pay {0} credit to place an advancement counter', 1),
        g.installed('corp').filter(advanceable),
        true,
        p,
        { purpose: 'advance' },
      ), vasilisaPay, { g, p })
    },
    subs: [tag()],
  },
  envelopment: {
    previewSubs: [end, end, end, end, selfTrash],
    printedSubs: () => [{ ...labeled(msg('Trash this ice.')), effect: selfTrash }],

    rez: orderAs('fixed', function* (g, p) {
      counter(p, 'power', 4)
    }),
    on: {
      turnStart: orderAs(g => g.active === 'corp' ? 'fixed' : 'inert', function* (g, p) {
        if (g.active === 'corp') counter(p, 'power', -1)
      }),
    },
    subs: (g, p) => [...eSubs(p.counters.power ?? 0), { ...labeled(msg('Trash this ice.')), effect: selfTrash }],
  },
  maskirovka: { subs: [gain(2), end] },
  stavka: {
    rez: function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Trash another installed card for +5 strength this run'),
        g.installed('corp').filter((t) => t !== p),
        true,
        p,
        { purpose: 'trash' },
      ), stavkaTrashCard, { g, p })
    },
    subs: [trash('program'), trash('program')],
  },
  bloop: {
    canRez: (g, p, discount) => discount === Infinity || harmonic(g).length > 0,
    additionalRezCost: function* (g, p) {
      return yield* follow(g.pick('corp', msg('Derez another harmonic ice'), harmonic(g), false, p), bloopDerezCost, {})
    },
    subs: [core(), trash('program'), trash('program')],
  },
  pulse: {
    demandsRunnerClicks: () => true,
    rez: when(attacked, click),
    subs: [
      risk({ credit: true }, function* (g, p) {
        yield* loss(harmonic(g).length)(g, p)
      }),
      spendOr('End the run', end),
    ],
  },
  hafrun: {
    rez: when(
      attacked,
      trashHandFor(msg('Trash a card to disable a breaker during this run'), function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Prevent this card from breaking subroutines'),
          g.installed('runner'),
          false,
          p,
        ), hafrunBlockProgram, { g, p })
      }),
    ),
    subs: [end],
  },
  vampyronassa: {
    subs: [
      loss(2),
      gain(2),
      net(2),
      function* (g, p) {
        return yield* follow(g.choose(
          'corp',
          msg('How many cards?'),
          [
            { value: 'none', ...labeled(msg('None')) },
            { value: 'draw-1', ...labeled(msg('Draw 1')) },
            { value: 'draw-2', ...labeled(msg('Draw 2')) },
          ],
          p,
        ), vampyronassaDraw, { g })
      },
    ],
  },
  klevetnik: {
    rez: when(attacked, function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Give the Runner 2 credits to blank a resource'),
        eligible(g, 'resource'),
        true,
        p,
      ), klevetnikMute, { g, p })
    }),
    subs: [end],
  },
  unsmiling_tsarevna: {
    rez: when(attacked, function* (g, p) {
      return yield* follow(g.yes('corp', msg('Give the Runner 2 credits to limit them to breaking 1 printed subroutine per encounter this run?'), p), tsarevnaRestrictBreaks, { g, p })
    }),
    subs: [tag(), net(2), mayDraw(2)],
  },
  anvil: {
    encounter: function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Trash another installed card to protect Anvil’s printed subroutines this encounter'),
        g.installed('corp').filter((t) => t !== p),
        true,
        p,
        { purpose: 'trash' },
      ), anvilTrashCost, { g, p })
    },
    subs: [
      chain(gain(1), loss(1)),
      risk({ trash: true }, function* (g, p) {
        return yield* follow(g.pick('runner', msg('Trash one installed card'), g.installed('runner'), false, p, { purpose: 'trash' }), anvilTrashTarget, { g })
      }),
    ],
  },
}

const hakarlDerez = after('hakarl_1_0', 'derez',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      q.rezzed = false
      const blocked = g.blockedIceSubtypes ??= new Set()
      blocked.add('bioroid')
      const effect = 'The Runner can’t use paid abilities printed on bioroid ice this turn.'
      turnChoice(g, p, { value: msg('Bioroid'), effect: msg(effect) })
      g.log(L.corp(L.text('Corp derezzes {card}', { card: L.card(q.card.title) }), L.card(p.card.title), L.msg(effect)))
      yield* g.emit('derez', q)
    }
  })

const waveChooseCard = after('wave', 'choose-card',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (!answer) return
    return yield* follow(g.pick(
      'corp',
      msg('Reveal ice and add it to HQ'),
      g.corp.deck.filter((t) => is(t, 'ice')),
      true,
      p,
    ), waveReveal, { g })
  })

const vasilisaPay = after('vasilisa', 'pay',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) return yield* follow(g.fund('corp', 1), vasilisaAdvance, { g, p, q })
  })

const stavkaTrashCard = after('stavka', 'trash-card',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) return yield* follow(g.trash(q), stavkaBoost, { g, p })
  })

const bloopDerezCost = after('bloop', 'derez-cost',
  function* (_: object, q: Piece | undefined): Flow<{ kind: 'derez'; card: Piece; }> {
    return { kind: 'derez', card: q! }
  })

const hafrunBlockProgram = after('hafrun', 'block-program',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      g.run!.flags['noBreak' + q.uid] = 1
      runChoice(g, p, { card: q, effect: msg('This card can’t break subroutines this run.') })
      const target = publicCard(q) ? L.card(q.card.title) : L.msg('A facedown card')
      g.log(L.source(p.card.title, target, L.msg('Can’t break subroutines this run')))
    }
  })

const vampyronassaDraw = after('vampyronassa', 'draw',
  function* ({ g }: { g: Game }, n: number): Flow {
    if (n) yield* g.draw('corp', n)
  })

const klevetnikMute = after('klevetnik', 'mute',
  function* ({ g, p }: { g: Game; p: Piece }, t: Piece | undefined): Flow {
    if (t) {
      g.gain('runner', 2)
      t.marks.muted = g.serial + (g.active === 'runner' ? 1 : 2)
      turnChoice(g, p, {
        card: t, mutes: true, effect: msg('This resource has no abilities through the end of Corp turn {0}.', g.turn + 1),
      }, t.marks.muted)
      g.log(L.line(t.owner, 'other', L.text('{card} loses its abilities until the end of the next Corp turn',
        { card: L.card(t.card.title) }), L.card(p.card.title)))
    }
  })

const tsarevnaRestrictBreaks = after('unsmiling_tsarevna', 'restrict-breaks',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.gain('runner', 2)
      g.run!.flags['printedLimit:' + p.uid] = 1
      g.log(L.source(p.card.title, L.text('Runner can break only {n} printed subroutine per encounter this run', { n: 1 })))
    }
  })

const anvilTrashCost = after('anvil', 'trash-cost',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) return yield* follow(g.trash(q), anvilBlockBreaks, { g, p })
  })

const anvilTrashTarget = after('anvil', 'trash-target',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.trashMany([q], 'runner')
  })

const waveReveal = after('wave', 'reveal',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
    g.shuffle('corp')
  })

const vasilisaAdvance = after('vasilisa', 'advance',
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    g.placeAdvancement(q, 1, p)
  })

const stavkaBoost = after('stavka', 'boost',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    strengthen(g, p, 5)
    if (duringRun(g)) g.log(L.line('corp', 'ice', L.text('{card} gains {n} strength this run', { card: L.card(p.card.title), n: 5 })))
  })

const anvilBlockBreaks = after('anvil', 'block-breaks',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.run!.boosts['printedLimit:' + p.uid] = 0
    g.log(L.source(p.card.title, L.msg('Runner can’t break printed subroutines this encounter')))
  })

const removeAdvancement = after('mestnichestvo', 'drain-credits',
  function* ({ g, p }: { g: Game; p: Piece }, accepted: boolean): Flow {
    if (!accepted) return
    counter(p, 'advancement', -1)
    g.log(L.corp(L.text('Corp removes {counter}', { counter: L.counter(1, 'advancement') }), L.card(p.card.title)))
    yield* loss(3)(g, p)
  })
