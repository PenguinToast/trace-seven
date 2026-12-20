import { legacyRDSearch, searchToHQ } from '../shared/deck.ts'
import { isTagged } from '../../requirements.ts'
import { biotech } from './biotech.ts'
import type { CardContext, Definition, Effect, Game, Piece } from '../../api.ts'
import { ask } from '../../effects.ts'
import { cardName, msg } from '../../messages.ts'
import { canAdvance } from '../../pieces.ts'
import { ability } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts, C } from '../shared/events.ts'

const tracerBonus = 1
const gene = ask({card:'genetic_resequencing',choose:'agenda-counter'},
  ({g,p}:CardContext) => g.pick(C,msg('Agenda counter'),g.corp.scored.filter(t => t.card.type === 'agenda'),true,p),
  function* ({g,p},t) { if(t) addCounters(g,t,'agenda',1,p) })
const grant = ask({card:'research_grant',choose:'additional-score'},
  ({g,p}:CardContext) => g.pick(C,msg('Score'),g.installed(C).filter(t => t.id === p.id && !g.flags.noScore && t.marks.noScore !== g.serial),true,p),
  function* ({g},t) { if(t) return yield* g.agenda(t,C,true) })
const renovation = (effect: Effect): Definition => ({
  faceup:true, when:{ advance: (_g,p,t) => t === p }, on:{advance:effect},
})
const targets = (g:Game,p:Piece) => g.installed(C).filter(t => t !== p && canAdvance(t))
const hollywood = ask({card:'hollywood_renovation',choose:'advance-another'},
  ({g,p}:CardContext) => g.pick(C,msg('Place {0}',p.counters.advancement>=6 ? 2 : 1),targets(g,p),true,p),
  function* ({g,p},t) { if(t) g.placeAdvancement(t,p.counters.advancement>=6 ? 2 : 1,p) })
const baitAmount = ask({card:'award_bait',choose:'counter-count'},
  ({g,p,t}: CardContext & {t: Piece}) => g.choose(C,msg('Advancement counters'),amounts(p.id === 'reboot_award_bait' ? 3 : 2),t),
  function* ({g,t,p},n) { if(n) g.placeAdvancement(t,n,p) })
const bait = ask({card:'award_bait',choose:'card-to-advance'},
  ({g,p}:CardContext) => g.pick(C,msg('Advancement counters'),g.installed(C).filter(canAdvance),true,p),
  function* (data,t) { if(t) return yield* baitAmount({...data,t}) })
const explode = ask({card:'explode_a_palooza',choose:'access-payout'},
  ({g,p}: CardContext) => g.yes(C,{prompt:cardName(p),yes:msg('Gain {0}₡',5)},p),
  function* ({g,p},yes) {if(yes) g.gain(C,5,p)})
const future = ask({card:'the_future_is_now',choose:'retrieve-from-deck'},
  ({g,p}:CardContext) => g.pick(C,msg('Add to HQ'),g.corp.deck,legacyRDSearch(g),p,{declineLabel:'Shuffle only'}),
  function* ({g},t) { searchToHQ(g, t ? [t] : [], false) })

export const sansanAgendas: Record<string, Definition> = {
  jinteki_biotech_life_imagined: biotech,
  genetic_resequencing: {score:(g,p) => gene({g,p})},
  research_grant: {score:(g,p) => grant({g,p})},
  self_destruct_chips: {mod:{opposingHandSize:() => -1}},
  oaktown_renovation: renovation(function* (g,p) {g.gain(C,p.counters.advancement>=5 ? 3 : 2,p)}),
  underway_renovation: renovation((g,p) => g.trashMany(g.runner.deck.slice(0,p.counters.advancement>=4 ? 2 : 1),C)),
  hollywood_renovation: renovation((g,p) => hollywood({g,p})),
  award_bait: {ai:{grantCounters:'advancement'},revealFromRD:true,access:(g,p) => bait({g,p})},
  explode_a_palooza: {revealFromRD:true,access:(g,p) => explode({g,p})},
  vanity_project: {},
  ancestral_imager: {on:{jackedOut:(g,p) => g.damage(1,'net',p)}},
  the_future_is_now: {score:(g,p) => future({g,p})},
  '15_minutes': {stolenActive:true,scoreEffect:C,
    abilities:ability({effect:msg('Shuffle into R&D')},msg('Shuffle into R&D'),1,function* (g,p) {
      g.move(p,'deck',C,'shuffle')
      g.shuffle(C)
    })},
  improved_tracers: {ai:{ subTrace: tracerBonus },mod:{
    strength:(g,_p,t) => +(!!t && t.card.type === 'ice' && g.subtype(t,'tracer')),
    subTraceStrength:() => tracerBonus,
  }},
  rebranding_team: {mod:{'subtype:advertisement':(_g,_p,t) => +(t?.card.type === 'asset')}},
  quantum_predictive_model: {revealFromRD:true,access:function* (g,p) { if(isTagged(g)) g.addToScore(p,C) }},
  global_food_initiative: {stolenActive:true,mod:{points:(g,p,t) => t===p && g.runner.scored.includes(t) ? -1 : 0}},
}
