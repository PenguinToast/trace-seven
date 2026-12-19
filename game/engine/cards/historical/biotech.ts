import { ask } from '../../effects.ts'
import type { CardContext, Definition, Piece } from '../../api.ts'
import { describe } from '../../actionTerms.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { canAdvance } from '../../pieces.ts'
import { identityAbility } from '../shared/characters.ts'

const id = 'jinteki_biotech_life_imagined'
const face = (p: Piece, i: number) => cardName({ id, title: p.card.faces[i - 1].title, face: i })
const result = (i: number) => [msg('2 net damage'), msg('Shuffle Archives into R&D'), msg('Place {0}', 4)][i-1]
const research = ask({card:id, choose:'secret-facility'},
  ({g,p}:CardContext) => g.choose('corp',msg('Secretly choose a facility'), p.card.faces.map((_, index) => {
    const effect = face(p,index+1), detail = result(index+1)
    return {value:index,...describe(joinMessages([effect,detail]),{effect,detail})}
  }),p),
  function* ({p},choice) { p.marks.secret=choice+1 })
const greenhouse = ask({card:id,choose:'greenhouse-target'},
  ({g,p}:CardContext) => g.pick('corp',msg('Place {0}',4),g.installed('corp').filter(canAdvance),false,p),
  function* ({g,p},t) { if(t) g.placeAdvancement(t,4,p) })

export const biotech: Definition = {
  on:{ setup:(g,p) => research({g,p}) },
  choice: (_g,p) => p.marks.secret && !p.marks.face
    ? {secret:true, value:face(p,p.marks.secret), effect:result(p.marks.secret)} : undefined,
  ...identityAbility(id,{caption:'Flip identity',clickCost:3},{effect:msg('Flip identity')},function* (g,p) {
    p.marks.face=p.marks.secret || 1
    g.disclose()
    g.logBoard({kind:'flip',uid:p.uid}, L.event(L.msg('Identity'), L.card(p)))
    switch(p.marks.face) {
      case 1: return yield* g.damage(2,'net',p)
      case 2:
        for(const t of [...g.corp.discard]) g.move(t,'deck','corp','shuffle')
        g.shuffle('corp')
        return
      case 3: return yield* greenhouse({g,p})
    }
  }),
}
