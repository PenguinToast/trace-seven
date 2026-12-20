import { cards } from '../../catalog.ts'
import { choiceValue, publicDesign } from '../../engine/api.ts'

const centralRuns = new Set(['aircheck', 'demolition_run', 'jailbreak', 'take_a_dive'])

// Only the audit sees the full position. Two choices that look identical
// on the private board can still cause different printed instructions.
export function answerCategory(rule, o, data, decision, c) {
  if (c.choose === 'run-server' && centralRuns.has(c.card)) return o.mode ?? o[choiceValue]
  if (rule === 'push_your_luck/secret-wager') {
    const amount = o[choiceValue] ?? o.mode
    if (amount > 0) return amount % 2 ? '#odd' : '#even'
  }
  if (rule === 'drive_by/expose-remote' || rule === 'pinhole_threading/other-root-card-to-access') {
    const target = data.g.installed('corp').find(t => t.uid === o.card)
    if (target) return target.card.type === 'agenda' ? 'agenda' : 'non-agenda'
  }
  // A card ID can double as a mode value (e.g. Breach and Exposé).
  // Identify naming only at the public declaration or title picker.
  if (o[publicDesign] || (cards[o[choiceValue]] && o.cardPick)) return '#name'
  return iceAnswer(rule, o, data, decision) ??
    programAnswer(rule, o, data) ??
    corpAnswer(rule, o) ??
    assetAnswer(rule, o, data) ??
    agendaAnswer(rule, o) ??
    rigAnswer(rule, o, data) ??
    classify(o, c)
}

// Numeric modes of these printed choices select different instructions,
// not quantities. Keep them separate even when both numbers are positive.
const enumerated = new Set([
  'effect',
  'income-or-damage',
  'pile',
  'ice-subtype',
  'secret-facility',
  'run-income',
  'secret-bid',
  'guess',
])
const classify = (o, c) => {
  if (o.answer != null) return o.answer ? 'yes' : 'no'
  if (o.kind === 'select' || o.cardPick || o.card || o.cardTarget) return '#target'
  const value = o.mode ?? o[choiceValue]
  if (o.pickPurpose === 'run' || o.server || o.pickPurpose === 'server') return '#server'
  if (typeof value === 'number') {
    if (enumerated.has(c.choose)) return '#' + value
    return value < 0 ? '#negative' : value === 0 ? '#zero' : '#positive'
  }
  if (typeof value === 'string' && /^shuffle:[01]$/.test(value)) return value
  if (typeof value === 'string' && /^[a-zA-Z][ A-Za-z0-9/-]*$/.test(value) && !/[A-Z0-9]{2}/.test(value)) return value
  return '#target'
}

// Fixed menus with printed bounds. Scalable bids and quantities (e.g.
// Draco's unrestricted payment) keep the common quantity classification.
const fixedAmounts = new Set([
  'gatekeeper/draw-count',
  'herald/advancement-amount',
  'otoroshi/advancements',
  'vampyronassa/cards-to-draw',
])

const advanceEitherSide = new Set([
  'akhet/card-to-advance',
  'slot_machine/advance-card',
  'clairvoyant_monitor/advance-target',
])

function iceAnswer(rule, o, data, decision) {
  if (fixedAmounts.has(rule)) return '#' + o.mode
  // The index identifies an instruction, even when two rows read alike.
  if (rule === 'mycoweb/subroutine-to-fire') return decision.focus.id + '/#' + (o.mode + 1)
  if (rule.endsWith('/@ice/fire-copied-subroutine')) return '#' + (o.mode + 1)
  if (advanceEitherSide.has(rule)) {
    for (const side of ['corp', 'runner']) if (data.g.installed(side).some(p => p.uid === o.card)) return side
  }
  if (rule === 'crick/install-from-archives' || rule === 'ablative_barrier/install-non-agenda') {
    const card = [...data.g.corp.hand, ...data.g.corp.discard].find(p => p.uid === o.card)
    if (card) return card.zone + (card.card.type === 'ice' ? '/ice' : '/root')
  }
  if (rule === 'hammer/@ice/trash-runner-card////resource-or-hardware')
    return data.g.installed('runner').find(p => p.uid === o.card)?.card.type
  if (rule === 'loot_box/stack-card-for-runner') {
    const card = data.g.runner.deck.slice(0, 3).find(p => p.id === o.id)?.card
    if (card) return !card.cost ? '#zero' : card.type === 'event' ? 'play-cost' : 'install-cost'
  }
}

function programAnswer(rule, o, data) {
  switch (rule) {
    case 'fawkes/@ice/mixed-boost-amount':
      return o.mode === 1 ? 'stealth-only' : 'additional-credit'
    case 'paperclip/@ice/boost-and-break-amount':
      return data.g.strength(data.p) + Number(o.mode ?? o[choiceValue]) < data.g.strength(data.g.run.ice) ? '#below-strength' : '#meets-strength'
    case 'surfer/swap-adjacent': {
      const ice = data.g.run.ice
      const row = data.g.servers.find(s => s.id === ice.server).ice
      return row.findIndex(p => p.uid === o.card) < row.indexOf(ice) ? '#inward' : '#outward'
    }
    case 'pawn/install-card':
      return data.g.runner.hand.some(p => p.uid === o.card) ? '#grip' : '#heap'
    case 'brahman/program-to-stack':
    case 'endless_hunger/installed-card':
    case 'musaazi/@ice/spend-virus-counter':
    case 'yusuf/@ice/spend-virus-counter':
      return data.p.uid === o.card ? '#self' : '#other'
    case 'wari/ice': {
      const ice = data.g.servers.flatMap(s => s.ice).find(p => p.uid === o.card)
      return data.g.subtype(ice, data.type) ? '#match' : '#miss'
    }
  }
}

function corpAnswer(rule, o) {
  if (rule === 'bad_times/memory') {
    const [virus, caissa] = o[choiceValue].split('/')
    return 'virus-' + virus + '-caissa-' + caissa
  }
  if (rule === 'fast_break/remote' || rule === 'psychokinesis/remote' ||
      rule === 'priority_construction/site' || rule === 'saraswati_mnemonics_endless_exploration/server')
    return o.server === 'new' ? 'new-remote' : 'existing-remote'
  if (rule === 'secure_and_protect/central-to-protect') return o.server
  const card = cards[o.id]
  if (o.kind !== 'select' || !card) return
  if (rule === 'reanimation_protocol/ice-to-install-and-rez-from-archives')
    return card.subtypes.includes('liability') ? 'liability' : 'non-liability'
  if (rule === 'trust_operation/archives-card-to-install-and-rez' || rule === 'restore/install' ||
      rule === 'big_deal/card-to-advance')
    return card.type === 'agenda' ? 'agenda' : 'other'
  if (rule === 'scapenet/chip-or-virtual-card-to-remove')
    return card.subtypes.includes('chip') ? 'chip' : 'virtual'
  if (rule === 'foxfire/trash-target') return card.subtypes.includes('link') ? 'link' : 'virtual-resource'
  if (rule === 'restoring_face/installed') return card.subtypes.find(t => ['clone', 'executive', 'sysop'].includes(t))
  if (rule === 'ad_blitz/install' || rule === 'retribution/trash-runner-card' || rule === 'product_recall/trash' ||
      rule === 'power_shutdown/installed-card') return card.type
}

// A single card picker can select different printed instructions.
function assetAnswer(rule, o, data) {
  if (o.card) {
    const corp = data.g?.corp
    switch (rule) {
      case 'cohort_guidance_program/trash-from-hq-or-reveal-in-archives':
        return corp.hand.some(t => t.uid === o.card) ? 'trash-hq' : 'reveal-archives'
      case 'mumbad_city_hall/search':
        return corp.deck.find(t => t.uid === o.card).card.type === 'operation' ? 'play' : 'install'
      case 'moon_pool/select-cards':
        return corp.discard.find(t => t.uid === o.card).card.type === 'agenda' ? 'agenda' : 'non-agenda'
      case 'vaporframe_fabricator/free-install-from-hq':
        return corp.hand.find(t => t.uid === o.card).card.type === 'ice' ? 'protect' : 'root'
    }
  }
  if (rule === 'alexa_belsky/prevent') {
    const n = o.mode
    if (n === 0) return '#zero'
    if (n === 1) return 'protect-none'
    return n >= 2 * data.g.corp.hand.length ? 'protect-all' : 'protect-some'
  }
  if (rule === 'c_i_fund/deposit') {
    const n = o.mode
    if (n === 0) return '#zero'
    return n + (data.p.counters.credit || 0) >= 6 ? 'funded' : 'below-six'
  }
}

const amounts = new Set([
  'award_bait/counter-count',
  'helium_3_deposit/power-counters',
  'kingmaking/draw-count',
  'profiteering/bad-publicity',
  'reduced_service/power-counters-to-buy',
  'veterans_program/remove-bad-publicity',
])

// These printed instructions change with the selected card type. A different
// copy of the same type usually changes only the identity of the target.
function agendaAnswer(rule, o) {
  if (amounts.has(rule)) return '#' + o.mode
  const card = o.id && cards[o.id]
  if (!card || o.mode === 'decline') return
  switch (rule) {
    case 'architect_deployment_test/free-install-and-rez':
    case 'eminent_domain/install-from-rd':
    case 'eminent_domain/install-from-hq':
    case 'new_construction/install-root':
      return card.type === 'agenda' ? 'agenda' : 'rezzable'
    case 'off_the_books/reveal-from-rd':
      return card.type === 'operation' ? 'operation' : 'installable'
    case 'intake/grip':
      return card.type === 'program' ? 'program' : 'virtual-resource'
    case 'perfect_recall/hq-card-to-protect':
      return card.type === 'agenda' ? 'steal' : 'trash'
    case 'sensor_net_activation/rez-bioroid':
      return card.type === 'ice' ? 'ice' : 'root'
  }
}

function rigAnswer(rule, o, data) {
  if (rule === 'capstone/select-cards' && o.card) {
    const target = data.g.runner.hand.find(t => t.uid === o.card)
    return data.g.rig.some(q => q.faceup && q.id === target.id) ? 'trash-and-draw' : 'trash-only'
  }
  if (rule === 'severnius_stim_implant/number')
    return o.mode < 4 ? 'one-extra-access' : 'multiple-extra-accesses'
  if (rule === 'assimilator/faceup' || rule === 'security_chip/boost-breaker') {
    const t = data.g.rig.find(t => t.uid === o.card)
    if (!t) return
    if (rule === 'assimilator/faceup') return t.card.type === 'event' ? 'trash-event' : 'turn-faceup'
    return data.g.subtype(t, 'cloud') ? 'cloud-breakers' : 'one-breaker'
  }
}
