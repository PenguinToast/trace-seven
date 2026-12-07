import { cardName, labeled, msg } from '../../messages.ts'
import { choiceLabel, type TrashType } from '../../gameplayMessages.ts'
import { risk } from '../../encounterData.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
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
  const q = yield* g.pick(
    'corp',
    msg('Place 1 advancement counter'),
    g.installed('corp').filter(advanceable),
    true,
    p,
    { purpose: 'advance' },
  )
  if (q) g.placeAdvancement(q, 1, p)
}

const fromProtectedServer = (_g: Game, p: Piece, t?: Piece) => !!t?.marks['from:' + p.server]

const trashOrEnd = (type: TrashType): Effect =>
  risk({ trash: true, end: 'run' }, function* (g, p) {
    if (!eligible(g, type).length) {
      if (
        (yield* g.choose(
          'corp',
          cardName(p.card.title),
          [
            { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
            { value: 'trash', ...choiceLabel({ kind: 'noTarget', type }) },
          ],
          p,
          'mode',
        )) === 0
      )
        g.endRun()
      return
    }
    const q = yield* g.pick('corp', msg('Trash a {0} or end the run', msg(type)), eligible(g, type), true, p,
      { purpose: 'trash', declineLabel: 'End the run' })
    if (q) yield* g.trash(q)
    else g.endRun()
  })

const resolveOther = (kind: string): Effect =>
  function* (g, p) {
    const opts = defenses(g).filter(
      (t) => t.rezzed && g.subtype(t, kind) && g.subs(t).length && (kind !== 'code gate' || t !== p),
    )
    const q = yield* g.pick('corp', msg('Resolve a subroutine on a {0}', msg(kind)), opts, false, p)
    if (!q) return
    const subs = g.subs(q)
    const i = yield* g.choose(
      'corp',
      msg('Choose a subroutine'),
      subs.map((s, i) => ({ value: i, mode: i, ...labeled(msg(s.label)), subEffect: s.effect.subEffect })),
      q, 'fireSub',
    )
    yield* g.fireSub(q, subs[i])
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
        yield* g.draw('corp', 1)
        const q = yield* g.pick(
          'corp',
          msg('Return an HQ card to the top of R&D'),
          g.corp.hand,
          true,
          p,
          { purpose: 'returnToDeck' },
        )
        if (q) g.move(q, 'deck')
      },
      chain(net(1), tag()),
      net(2),
    ],
  },
  mycoweb: {
    subs: [
      function* (g, p) {
        const q = yield* g.pick(
          'corp',
          msg('Install ice from Archives at no cost'),
          g.corp.discard.filter((t) => is(t, 'ice')),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (q) yield* g.install(q, undefined, Infinity)
      },
      function* (g, p) {
        const q = yield* g.pick(
          'corp',
          msg('Rez ice for 2 credits less'),
          defenses(g).filter((t) => !t.rezzed),
          true,
          p,
        )
        if (q) yield* g.rez(q, 2)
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
        if (
          (yield* g.choose(
            'runner',
            cardName(p.card.title),
            [
              { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
              { value: 'damage', ...labeled(msg('Suffer 3 net damage')), subEffect: { damage: 3 } },
            ],
            p,
            'mode',
          )) === 0
        )
          g.endRun()
        else yield* g.damage(3, 'net', p, true)
      }),
    ],
  },
  doomscroll: { subs: [tag(), net(1), when((g) => g.runner.tags >= 2, net(2))] },
  n_pot: { iceBreakCost: 3, subs: [end, when((g) => threat(g) >= 2, end), when((g) => threat(g) >= 4, end)] },
  biawak: {
    rezDiscount: (g) => (g.corp.scored.some((t) => !t.marks.noForfeit) ? 10 : 0),
    payRez: function* (g, p, cost) {
      const q = yield* g.pick(
        'corp',
        msg('Forfeit an agenda to reduce the rez cost by 10'),
        g.corp.scored.filter((t) => !t.marks.noForfeit),
        g.money('corp', 'rez', p) >= cost,
        p,
        { purpose: 'forfeit', verb: 'Forfeit' },
      )
      if (!q) return cost
      yield* forfeit(g, q)
      return Math.max(0, cost - 10)
    },
    subs: [trashOrEnd('program'), trashOrEnd('resource'), end],
  },
  kessleroid: { subs: [end, end], mod: { cannotTrash: (g, p, t) => Number(t === p) } },
  syailendra: {
    advanceable: true,
    encounter: when((g, p) => adv(p) >= 3, advance),
    subs: [advance, loss(2), net(1)],
  },
  flyswatter: { rez: when(attacked, purge), subs: [end] },
  lamplighter: {
    when: { score: fromProtectedServer, steal: fromProtectedServer },
    on: { score: selfTrash, steal: selfTrash },
    subs: [payOr(3, 'Take 1 tag', tag()), when((g) => g.runner.tags > 0, end)],
  },
}
