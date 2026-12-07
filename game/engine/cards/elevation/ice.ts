import type { Definition, Effect, Flow, Game, Piece, Subroutine } from '../../api.ts'
import { after, follow } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { choiceLabel, type TrashType } from '../../gameplayMessages.ts'
import { risk } from '../../encounterData.ts'
import { forfeit } from '../shared/extras.ts'
import {
  adv,
  advanceable,
  attacked,
  chain,
  core,
  defenses,
  eligible,
  end,
  installFrom,
  is,
  loss,
  net,
  payOr,
  purge,
  selfTrash,
  tag,
  threat,
  trash,
  when,
} from '../shared/ice.ts'

const advance: Effect = function* (g, p) {
  return yield* follow(g.pick(
    'corp',
    msg('Place 1 advancement counter'),
    g.installed('corp').filter(advanceable),
    true,
    p,
    { purpose: 'advance' },
  ), syailendraAdvance, { g, p })
}

const fromProtectedServer = (_g: Game, p: Piece, t?: Piece) => !!t?.marks['from:' + p.server]

const trashOrEnd = (type: TrashType): Effect =>
  risk({ trash: true, end: 'run' }, function* (g, p) {
    if (!eligible(g, type).length) {
      return yield* follow(g.choose(
        'corp',
        cardName(p.card.title),
        [
          { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
          { value: 'trash', ...choiceLabel({ kind: 'noTarget', type }) },
        ],
        p,
        'mode',
      ), trashOrEndNoTarget, { g })
    }
    return yield* follow(g.pick('corp', msg('Trash a {0} or end the run', msg(type)), eligible(g, type), true, p,
      { purpose: 'trash', declineLabel: 'End the run' }), trashOrEndResolve, { g })
  })

const resolveOther = (kind: string): Effect =>
  function* (g, p) {
    const opts = defenses(g).filter(
      (t) => t.rezzed && g.subtype(t, kind) && g.subs(t).length && (kind !== 'code gate' || t !== p),
    )
    return yield* follow(g.pick('corp', msg('Resolve a subroutine on a {0}', msg(kind)), opts, false, p), mycowebChooseSubroutine, { g })
  }

export const iceCards: Record<string, Definition> = {
  bumi_1_0: {
    iceBreakCost: -1,
    rez: when(attacked, trash('trojan', true)),
    subs: [trash('program'), core()],
  },
  scatter_field: {
    strength: (g, p) => (g.servers.find((s) => s.id === p.server)?.ice.length === 1 ? 4 : 0),
    subs: [installFrom(), end],
  },
  empiricist: {
    subs: [
      function* (g, p) {
        return yield* follow(g.draw('corp', 1), empiricistChooseCard, { g, p })
      },
      chain(net(1), tag()),
      net(2),
    ],
  },
  mycoweb: {
    subs: [
      function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Install ice from Archives at no cost'),
          g.corp.discard.filter((t) => is(t, 'ice')),
          true,
          p,
          { installDiscount: Infinity },
        ), mycowebInstall, { g })
      },
      function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Rez ice for 2 credits less'),
          defenses(g).filter((t) => !t.rezzed),
          true,
          p,
        ), mycowebRez, { g })
      },
      resolveOther('sentry'),
      resolveOther('code gate'),
    ],
  },
  semak_samun: {
    ai: { fracterOnly: true },
    maxPrintedBreak: (g, p, t) => (is(t, 'fracter') ? Infinity : 0),
    subs: [
      risk({ end: 'unless', damage: 3 }, function* (g, p) {
        return yield* follow(g.choose(
            'runner',
            cardName(p.card.title),
            [
              { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
              { value: 'damage', ...labeled(msg('Suffer 3 net damage')), subEffect: { damage: 3 } },
            ],
            p,
            'mode',
          ), semakResolveSubroutine, { g, p })
      }),
    ],
  },
  doomscroll: { subs: [tag(), net(1), when((g) => g.runner.tags >= 2, net(2))] },
  n_pot: { iceBreakCost: 3, subs: [end, when((g) => threat(g) >= 2, end), when((g) => threat(g) >= 4, end)] },
  biawak: {
    rezDiscount: (g) => (g.corp.scored.some((t) => !t.marks.noForfeit) ? 10 : 0),
    payRez: function* (g, p, cost) {
      return yield* follow(g.pick(
        'corp',
        msg('Forfeit an agenda to reduce the rez cost by 10'),
        g.corp.scored.filter((t) => !t.marks.noForfeit),
        g.money('corp', 'rez', p) >= cost,
        p,
        { purpose: 'forfeit', verb: 'Forfeit' },
      ), biawakForfeit, { g, cost })
    },
    subs: [trashOrEnd('program'), trashOrEnd('resource'), end],
  },
  kessleroid: { ai: { untrashable: true }, subs: [end, end], mod: { cannotTrash: (g, p, t) => Number(t === p) } },
  syailendra: {
    advanceable: true,
    encounter: when((g, p) => adv(p) >= 3, advance),
    subs: [advance, loss(2), net(1)],
  },
  flyswatter: { ai: { purgeOnRez: true }, rez: when(attacked, purge), subs: [end] },
  lamplighter: {
    when: { score: fromProtectedServer, steal: fromProtectedServer },
    on: { score: selfTrash, steal: selfTrash },
    subs: [payOr(3, 'Take 1 tag', tag()), when((g) => g.runner.tags > 0, end)],
  },
}

const syailendraAdvance = after('syailendra', 'advance',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const trashOrEndResolve = after('trash-or-end', 'resolve',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.trash(q)
    else g.endRun()
  })

const mycowebChooseSubroutine = after('mycoweb', 'choose-subroutine',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (!q) return
    const subs = g.subs(q)
    return yield* follow(g.choose(
      'corp',
      msg('Choose a subroutine'),
      subs.map((s, i) => ({ value: i, mode: i, ...labeled(msg(s.label)), subEffect: s.effect.subEffect })),
      q, 'fireSub',
    ), mycowebFireSubroutine, { g, q, subs })
  })

const empiricistChooseCard = after('empiricist', 'choose-card',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick(
      'corp',
      msg('Return an HQ card to the top of R&D'),
      g.corp.hand,
      true,
      p,
      { purpose: 'returnToDeck' },
    ), empiricistReturnCard, { g })
  })

const mycowebInstall = after('mycoweb', 'install',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.install(q, undefined, Infinity)
  })

const mycowebRez = after('mycoweb', 'rez',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.rez(q, 2)
  })

const semakResolveSubroutine = after('semak_samun', 'resolve-subroutine',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    if (answer === 0)
      g.endRun()
    else yield* g.damage(3, 'net', p, true)
  })

const biawakForfeit = after('biawak', 'forfeit',
  function* ({ g, cost }: { g: Game; cost: number }, q: Piece | undefined): Flow<number> {
    if (!q) return cost
    return yield* follow(forfeit(g, q), biawakDiscount, { cost })
  })

const mycowebFireSubroutine = after('mycoweb', 'fire-subroutine',
  function* ({ g, q, subs }: { g: Game; q: Piece; subs: Subroutine[] }, i: number): Flow {
    yield* g.fireSub(q, subs[i])
  })

const empiricistReturnCard = after('empiricist', 'return-card',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) g.move(q, 'deck')
  })

const biawakDiscount = after('biawak', 'discount',
  function* ({ cost }: { cost: number }): Flow<number> {
    return Math.max(0, cost - 10)
  })

const trashOrEndNoTarget = after('trash-or-end', 'no-target',
  function* ({ g }: { g: Game }, choice: number): Flow {
    if (choice === 0) g.endRun()
  })
