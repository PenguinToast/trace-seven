import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { turnLimit } from '../../turnLimits.ts'
import type { Definition, Game, Piece, Subroutine } from '../../api.ts'
import { C, R, own } from '../shared/resources.ts'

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
          effect: risk({ damage: 1 }, function* (g, p) {
            yield* g.damage(1, 'net', p)
            yield* g.draw(R, 1)
          }),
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
        if (!g.flags.iceRezzed) {
          yield* g.trash(p)
          return
        }
        if (
          yield* g.choose(
            R,
            cardName(p.card.title),
            [
              { value: 'draw', ...labeled(msg('Draw 2 cards')) },
              { value: 'remove-tag', ...labeled(msg('Remove 1 tag')) },
            ],
            p,
          )
        )
          yield* g.removeTags(1, p)
        else yield* g.draw(R, 2)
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
        yield* g.trash(p)
        g.gain(R, 4)
        yield* g.draw(R, 1)
      },
    },
    mod: { points: (_g, p, t) => (p === t ? -1 : 0) },
  },
}
