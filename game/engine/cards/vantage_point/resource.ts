import type { Definition, Effect, Flow, Game, Piece, Subroutine } from '../../api.ts'
import { after, follow } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { turnLimit } from '../../turnLimits.ts'
import { C, R, own } from '../shared/resources.ts'

export const stickAndPokeSub: Effect = risk({ damage: 1 }, function* (g, p) {
  return yield* follow(g.damage(1, 'net', p), vantagePointResourceStickAndPokeSubAfterDamage, { g })
})

const compatible = (g: Game, p: Piece, t: Piece) =>
  t.card.type === 'resource' && t.card.unique && ['companion', 'connection'].some((x) => g.subtype(t, x))
    ? 1
    : 0

export const resourceCards: Record<string, Definition> = {
  hackerspace: {
    hostDiscount: compatible,
    mod: {
      handSize: (g, p) =>
        ['companion', 'connection'].every((x) => g.hosted(p).some((t) => g.subtype(t, x))) ? 2 : 0,
    },
  },
  nurse_hanh: {
    when: { archivesFlipped: (g) => g.flags.archivesFlipped >= 2 },
    on: {
      archivesFlipped: function* (g) {
        yield* g.draw(R, 2)
      },
    },
  },
  stick_and_poke: {
    turnLimits: [turnLimit('Extra subroutine', g => g.flags.encounters)],
    when: { encounter: (g) => g.flags.encounters === 1 },
    on: {
      encounter: function* (g, p, ice) {
        const sub: Subroutine = {
          ...labeled(msg('Do 1 net damage. The Runner draws 1 card.')),
          native: false,
          origin: 'before',
          effect: stickAndPokeSub,
        }
        const list = (g.run!.beforeSubs ??= [])
        list.unshift(sub)
        if (!ice?.marks.suppressHost) g.run!.subs.unshift({ ...sub, broken: false, fired: false })
      },
    },
  },
  underdome_irregulars: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        if (!g.flags.iceRezzed) return yield* g.trash(p)
        return yield* follow(g.choose(
            R,
            cardName(p.card.title),
            [
              { value: 'draw', ...labeled(msg('Draw 2 cards')) },
              { value: 'remove-tag', ...labeled(msg('Remove 1 tag')) },
            ],
            p,
          ), underdomeIrregularsOnActionEndAfterChoose, { g, p })
      },
    },
  },
  word_on_the_street: {
    scoreEffect: 'corp',
    when: {
      beforeScore: (g, p, t) => p.zone === 'installed' && t?.installed === g.serial,
      score: (g, p, t) => p.zone === 'installed' && t?.installed !== g.serial,
    },
    on: {
      beforeScore: function* (g, p) {
        g.addToScore(p, C)
        p.marks.noForfeit = 1
      },
      score: function* (g, p) {
        return yield* follow(g.trash(p), wordOnTheStreetOnScoreAfterTrash, { g })
      },
    },
    mod: { points: (_g, p, t) => (p === t ? -1 : 0) },
  },
}

const vantagePointResourceStickAndPokeSubAfterDamage = after('vantage_point-resource', 'stick-and-poke-sub-after-damage',
  function* ({ g }: { g: Game }): Flow {
    yield* g.draw(R, 1)
  })

const underdomeIrregularsOnActionEndAfterChoose = after('underdome_irregulars', 'on-action-end-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    if (answer)
      yield* g.removeTags(1, p)
    else yield* g.draw(R, 2)
  })

const wordOnTheStreetOnScoreAfterTrash = after('word_on_the_street', 'on-score-after-trash',
  function* ({ g }: { g: Game }): Flow {
    g.gain(R, 4)
    yield* g.draw(R, 1)
  })
