import { cardName, english, joinMessages, msg, serverName, type Message } from '../engine/messages.ts'
import { central } from '../engine/state.ts'
import { cards } from '../catalog.ts'
import { activeBreakers, supports } from '../ai/breakerClasses.ts'
import type { Action, Server, View } from '../types.ts'

// In a starter remote, a hidden card could be Urtica Cipher.
// The Runner sees the counters, never the agenda's scoring requirement.
function ambushDamage(server: Server) {
  if (central(server.id)) return 0
  if (server.root.some(f => f.id && cards[f.id].type !== 'upgrade')) return 0
  const hidden = server.root.filter(f => !f.id)
  return hidden.length ? 2 + Math.max(...hidden.map(f => f.counters?.advancement ?? 0)) : 0
}

function starterCorp(v: View) {
  const advance = v.actions.find(a => a.kind === 'advance' && a.id && cards[a.id].type === 'agenda')
  if (advance) {
    const card = v.servers.flatMap(s => s.root).find(f => f.uid === advance.card)
    if (card?.id && card.advancement) {
      const left = card.advancement - (card.counters?.advancement ?? 0)
      if (left > 0)
        return msg(left === 1
          ? '{0} needs {1} more advancement counter. Each costs 1 click and 1 credit. If you can’t score this turn, save enough to rez your ice.'
          : '{0} needs {1} more advancement counters. Each costs 1 click and 1 credit. If you can’t score this turn, save enough to rez your ice.',
          cardName(cards[card.id]), left)
    }
  }
  if (!v.corp.credits && v.servers.some(s => s.root.some(f => f.id && cards[f.id].type === 'agenda')))
    return 'Gain credits. Each advancement costs 1 click and 1 credit.'
  if (v.actions.some(a => a.kind === 'advance' && a.id === 'urtica_cipher'))
    return 'An advancement counter on Urtica Cipher makes it look like an agenda. You can leave it facedown. If the Runner accesses it here, they take 2 damage plus 1 per counter.'
  if (v.corp.hand.length > v.corp.handSize)
    return 'You’re over your hand limit. What can you play or install before you discard? Agendas are still at risk in Archives.'
  if (v.corp.hand.some(f => f.id && cards[f.id].type === 'agenda')) {
    const guarded = v.servers.find(s => !central(s.id) && s.ice.length && !s.root.length &&
      v.actions.some(a => a.kind === 'play' && a.server === s.id && a.id && cards[a.id].type === 'agenda'))
    if (guarded)
      return msg('{0} is empty and still has ice. Can you protect a new agenda there until you score it?', serverName(guarded.label))
    return 'You have an agenda in HQ. Where could you install it? Check the Runner’s breakers before you choose your ice.'
  }
  return 'Check the ice on R&D. Can the Runner get through before you draw your next agenda?'
}

const prepareNextRun = 'You got into R&D this turn. Draw or earn credits before you try again next turn.'
const basicRun = 'Select R&D to run it. One breach per round counts, even without Conduit.'

// In free play the next draw is unknown. Point to a legal preparation
// only once the Runner knows Palisade guards the current objective.
function prepareForPalisade(v: View) {
  const mission = v.mission
  if (v.side !== 'runner' || mission?.id !== 'receipt') return
  const ice = v.servers.find(s => mission.targets.includes(s.id))?.ice.find(f => f.id === 'palisade')
  if (!ice) return
  const gain = v.actions.find(a => a.kind === 'credit')
  if (v.rig.some(f => f.id === 'cleaver')) {
    if (gain && v.runner.credits < 1)
      return { action: gain, reason: 'Gain 1 credit to pay for Cleaver’s Break all.' }
    return
  }
  const install = v.actions.find(a => a.kind === 'play' && a.id === 'cleaver')
  if (install) return { action: install, reason: 'Install Cleaver for 3 credits. Save 1 more to get past Palisade.' }
  if (v.runner.hand.some(f => f.id === 'cleaver')) {
    if (gain && v.runner.credits < 3)
      return { action: gain, reason: 'Gain credits. Cleaver costs 3 to install. Save 1 more to get past Palisade.' }
    return
  }
  if (activeBreakers(v).some(f => supports(f.id!, ice))) return
  if (v.decklist && (v.decklist.cleaver ?? 0) <= v.runner.discard.filter(f => f.id === 'cleaver').length) return
  const draw = v.actions.find(a => a.kind === 'draw')
  if (draw) return { action: draw, reason: 'Draw to look for Cleaver. It’s an icebreaker, a program that can stop subroutines on barriers like Palisade.' }
}

export function lessonHint(v: View, suggestion?: { action: Action; reason: string }) {
  if (v.side !== 'runner' || v.phase !== 'action') return suggestion
  if (v.mission?.id !== 'terms') return prepareForPalisade(v) ?? suggestion
  // A second breach this turn won't count. Without a virus counter,
  // Conduit's run would show the same card as a basic run.
  if (v.mission.progress[1] && v.runner.credits < 2) {
    const action = v.actions.find(a => a.kind === 'credit')
    if (action) return { action, reason: prepareNextRun }
  }
  if (suggestion?.action.kind === 'ability' && suggestion.action.id === 'conduit' &&
      !v.rig.find(f => f.uid === suggestion.action.card)?.counters?.virus) {
    const action = v.actions.find(a => a.kind === 'run' && a.server === 'rd')
    if (action) return { action, reason: basicRun }
  }
  return suggestion
}

// Only consult the viewing seat's snapshot. The advice follows mission
// progress after a rewind and also works with a substituted deck.
export function coach(v: View) {
  const tip = coachTip(v)
  return typeof tip === 'object' ? english(tip) : tip
}

// Keep the source and its public references until the table renders the tip.
export function coachTip(v: View): string | Message | undefined {
  if (v.winner || v.decision !== v.side) return
  const runner = v.side === 'runner'
  const player = v[v.side]
  const can = (kind: string, id?: string) => v.actions.some((a) => a.kind === kind && (!id || a.id === id))
  const installed = (id: string) => v.rig.some((f) => f.id === id)
  const canInstall = (id: string) => !installed(id) && can('play', id)
  const inHand = (id: string) => player.hand.some((f) => f.id === id)
  const economy = runner ? 'sure_gamble' : 'hedge_fund'
  const mission = v.mission?.id
  const optional = (id: string) => v.focus?.id === id && v.actions.some(a => a.answer === true)
  if (mission === 'license' && optional('zahya_sadeghi_versatile_smuggler'))
    return 'Zahya Sadeghi pays 1 credit per card accessed on an HQ or R&D run, once per turn. Choose Yes unless you expect a bigger run this turn.'
  const [count, second] = v.mission?.progress ?? []
  const targets = v.servers.filter((s) => v.mission?.targets.includes(s.id))
  const site = v.servers.find(s => s.id === v.run?.server)
  const ice = v.run?.ice ? v.servers.flatMap(s => s.ice).find(f => f.uid === v.run?.ice) : undefined
  if (v.phase === 'mulligan') {
    if (player.hand.some((c) => c.id === economy))
      return msg('Keep this hand for {0}. Pay 5 credits to gain 9.', cardName(cards[economy]))
    return runner
      ? 'Look for income and a breaker. You can redraw your whole hand once.'
      : 'Look for cheap ice and income. You can redraw your whole hand once.'
  }
  if (v.phase === 'access' && runner) {
    const steal = v.actions.some((a) => a.access === 'steal')
    const trash = v.actions.some((a) => a.access === 'trash')
    if (mission === 'envelopes' && targets.some((s) => s.root.some((f) => f.uid === v.focus?.uid))) {
      if (steal) return 'Steal this agenda to cut one of the vendor’s connections to the chassis.'
      if (trash) return 'Trash this card to cut the vendor’s connection here. Leaving it won’t count.'
      if (
        v.focus?.id &&
        cards[v.focus.id].type === 'agenda' &&
        player.other.some((f) => f.id === 'pinhole_threading')
      )
        return 'Try a direct run on this remote. Pinhole Threading can’t take an agenda.'
    }
    if (steal) return 'Steal this agenda to put it in your score area. You get its points even if the Corp never advanced it.'
    if (trash) return 'Trashing sends this card to Archives, the Corp’s discard pile. Check the cost before deciding whether to leave it.'
    if (mission === 'terms' && v.runSource?.id === 'conduit' && v.accessing?.from === 'rd' &&
        v.accessing.index > 1)
      return 'This is an extra card from Conduit. Leaving it keeps it in R&D. You keep your virus counters too.'
    if (site?.id === 'rd' && !v.servers.some(s => s.root.some(f => f.uid === v.focus?.uid)))
      return 'Leaving this card keeps it in R&D. If you run again before the Corp draws, you may see the same card.'
    if (v.actions.some(a => a.access === 'leave'))
      return 'Access lets you see the card. Leave it where it is to finish this access.'
  }
  if (v.phase === 'movement' && can('jack-out')) {
    if (!mission && site && player.hand.length < ambushDamage(site))
      return 'If that card is Urtica Cipher, you have too few cards in hand to survive it. Choose Jack out to end the run safely.'
    if (ice && !ice.rezzed)
      return 'You passed the facedown ice. It stays installed, so the Corp can rez it on a later run.'
    return (v.run?.position ?? 0) > 1
      ? 'Approach the next piece of ice, or jack out to end the run.'
      : 'You’re past all the ice. Approach the server to try to get inside, or jack out to retreat.'
  }
  if (v.phase === 'approach-ice' && !runner) {
    if (!ice || ice.rezzed) return
    const rez = v.actions.find(a => a.kind === 'rez' && a.card === ice.uid)
    if (!rez) return 'You can’t rez this ice now. The Runner passes it while it’s facedown. It stays installed for later runs.'
    if (ice.id === 'ping')
      return 'Rez Ping now. The Runner gets a tag even if they break its subroutine.'
    if (rez.creditCost == null) return 'Select the ice to rez it. It turns faceup and stays active. Leave unrezzed keeps it hidden and lets the Runner past this time.'
    return msg(rez.creditCost === 1
      ? 'Select the ice to rez it for {0} credit. It turns faceup and stays active. Leave unrezzed keeps it hidden and lets the Runner past this time.'
      : 'Select the ice to rez it for {0} credits. It turns faceup and stays active. Leave unrezzed keeps it hidden and lets the Runner past this time.',
      rez.creditCost)
  }
  if (v.phase === 'encounter-ice' && runner) {
    if (ice?.subs?.every((s) => s.broken || s.fired)) return 'No subroutines left to fire. Continue past this ice.'
    if (!mission && ice?.id === 'tithe' && player.hand.length > 0 && !ice.subs?.some(s => s.broken || s.fired))
      return 'Neither line stops you. If you let both fire, you lose a random card and the Corp gains 1 credit.'
    if (can('dynamic-ability'))
      return ice?.subs && ice.subs.length > 1
        ? 'Break all includes any boost. Or pick lines and confirm. The rest fire in order.'
        : 'Use Break all on your breaker to cancel this subroutine for this encounter. The price includes any strength boost.'
    if (can('runner-ability') && ice?.id === 'bran_1_0')
      return 'Brân lets you break a subroutine for 1 click. Both copies of “End the run” need to be broken to get past it.'
    if (ice?.subs && ice.subs.length > 1 && v.actions.some(a => a.breakQuote))
      return 'Select the lines you want to break. Check the price and confirm. Unbroken lines take effect from top to bottom.'
    if (ice?.id === 'palisade' && mission === 'receipt')
      return 'Palisade’s subroutine ends the run. For your next run here, have Cleaver installed and a credit ready to break it.'
    if (ice?.id === 'whitespace' && mission === 'terms')
      return 'Whitespace can take 3 credits and end the run. Have Unity installed and 2 credits ready for Break all.'
    return 'Unbroken subroutines fire from top to bottom. Match your breaker to the ice type.'
  }
  if (mission === 'terms' && optional('conduit'))
    return 'Choose Yes for an extra card on your next Conduit run.'
  if (can('score')) {
    if (mission === 'line') return 'Check that ice protects the agenda, then score it for free.'
    if (mission === 'ballots' && count === 1)
      return 'Score the second agenda in a different remote to complete the shift change.'
    return 'Select the ready agenda to score it. Scoring reveals it and claims its points. You don’t rez agendas or spend a click to score.'
  }
  if (v.actions.some(a => a.discardCount))
    return runner
      ? 'Keep a way past all three ice types, even ones you haven’t seen. If a breaker is already in your rig, a spare copy is often a good discard.'
      : 'Discards go facedown to Archives. Keep agendas if you can. The Runner can still steal them there.'
  if (!mission && !runner && can('rez', 'nico_campaign'))
    return v.phase === 'start-window' && v.active === 'corp'
      ? 'Rez Nico Campaign now to collect 3 credits as your turn begins.'
      : 'Leave Nico Campaign facedown until just before your next turn begins. You’ll still get the first payout, and you save the rez cost if the Runner trashes it first.'
  if (!mission && !runner && can('rez', 'regolith_mining_license'))
    return 'Keep Regolith Mining License facedown until you want the credits. On your turn, rez it, then spend 1 click to take 3 credits.'
  if (v.phase === 'start-window' && (!mission || ['receipt', 'terms', 'license', 'line'].includes(mission)))
    return v.active === 'corp'
      ? 'Once both players pass, turn-start effects resolve. Then the Corp draws a card for free.'
      : 'Once both players pass, turn-start effects resolve. Then the Runner can spend clicks.'
  if (v.phase !== 'action' || v.active !== v.side) return
  if (mission === 'license' && second && player.points >= 2 && !player.tags)
    return 'You got into HQ, have enough points and cleared your tags. End your turn now to win.'
  if (!player.clicks)
    return 'Out of clicks. End your turn when ready. Your credits carry over and you’ll get fresh clicks next turn.'
  const preparation = prepareForPalisade(v)
  if (preparation) return preparation.reason
  if (v.turn === 1 && can('play', economy))
    return msg('Select {0} in your hand while you have 5 credits. It pays 9.', cardName(cards[economy]))
  if (runner && can('remove-tag'))
    return 'Tags let the Corp trash your resources. You can spend a click and 2 credits to remove one.'
  if (mission === 'license' && player.hand.length < 4 && can('draw'))
    return 'This Corp can tag you and deal 4 damage. End your turn with at least 4 cards in hand to survive it.'
  if (!mission && runner && can('draw')) {
    const risk = v.servers.find(s => player.hand.length < ambushDamage(s))
    if (risk)
      return msg('{0} could hide {2}. To survive it, reach the card with at least {1} cards in hand. Draw first or try another server.',
        serverName(risk.label), ambushDamage(risk), cardName(cards.urtica_cipher))
  }
  if (runner && player.hand.length <= 1 && can('draw'))
    return 'Draw before running. Damage trashes cards at random. If it exceeds the cards in your grip, you flatline and lose.'
  if (!mission) {
    if (!runner && can('play', 'end_of_the_line') && v.runner.hand.length < 4)
      return 'The Runner is tagged and has fewer than 4 cards. Play End of the Line for 4 damage.'
    if (!runner) return starterCorp(v)
    const target = v.servers.find(s => ambushDamage(s) > 2 && v.actions.some(a => a.kind === 'run' && a.server === s.id))
    if (target)
      return msg('The Corp may be close to scoring in {0}. Can you pay to get past the ice? Keep at least {1} cards in hand in case it’s {2}.',
        serverName(target.label), ambushDamage(target), cardName(cards.urtica_cipher))
    const unguarded = v.servers.find(s => !s.ice.length && (s.id === 'hq' || s.id === 'rd' || ambushDamage(s)) &&
      v.actions.some(a => a.kind === 'run' && a.server === s.id))
    if (unguarded)
      return msg('{0} has no ice. What could you find there for just 1 click?', serverName(unguarded.label))
    return 'Pick a server. Which ice can stop you? Check your breakers and credits before you run.'
  }
  const open = targets.find((s) => !s.ice.length)
  switch (mission) {
    case 'theft':
      return 'Try a run on HQ. You see one random card from the Corp’s hand each time you get in.'
    case 'receipt':
      if (count === 0) {
        if (targets[0]?.ice.some((f) => f.id === 'bran_1_0'))
          return 'Select HQ with at least 3 clicks left. Use 2 to break both copies of End the run on Brân.'
        return 'Select HQ on the board to run it. Get inside HQ first, then Archives.'
      }
      return 'Select Archives to run it. Getting inside counts even if the discard pile is empty.'
    case 'terms':
      if (second)
        return prepareNextRun
      if (!open && !installed('unity')) {
        if (canInstall('unity')) return 'Install Unity. It can break code gates such as Whitespace.'
        if (inHand('unity')) return 'Gain credits to install Unity for 3. Save 2 more for Whitespace.'
        return 'Draw to find Unity. It can break the code gate protecting R&D.'
      }
      if (canInstall('conduit') && player.credits >= 6 && player.clicks >= 2)
        return 'Install Conduit for 4 credits, then use it to run R&D. Keep 2 credits for Unity.'
      if (count === 1 && player.clicks === 4 && !player.credits && installed('conduit') &&
          targets.some(s => s.ice.some(f => f.id === 'whitespace')))
        return 'How will you get into R&D again? You have 4 clicks and no credits. Budget 2 credits for Unity and 1 click for the run.'
      if (!open && player.credits < 2)
        return 'Gain 1 credit per click. You need 2 for Unity to break Whitespace.'
      const counters = v.rig.find(f => f.id === 'conduit')?.counters?.virus
      if (counters)
        return msg('Run with {1} to see {0} cards. A regular run on R&D shows you just the top card.', counters + 1, cardName(cards.conduit))
      return basicRun
    case 'license':
      if (player.tags) return 'Keep a click for each tag. Earn 2 credits to remove one.'
      if (!second && player.points >= 2)
        return 'Breach HQ this turn. Leave time to shake a tag before you end the turn.'
      if (canInstall('docklands_pass'))
        return 'Docklands Pass gives you a second card on your first HQ breach each turn.'
      return 'Steal 2 points from any server. You can collect them on different turns.'
    case 'line': {
      const remote = v.servers.find(s => s.root.some(f => f.id && cards[f.id].type === 'agenda'))
      if (!remote) return 'Install an agenda from HQ in a remote protected by ice. Score there to win.'
      if (!remote.ice.length) return msg('Install ice in front of {0} before you score. To finish this goal, the agenda needs ice in front of it when you score.', serverName(remote.label))
      if (!player.credits) return 'Gain credits. Each advancement costs 1 click and 1 credit.'
      return msg('Select the agenda in {0} to advance it. Keep enough credits to rez your ice.', serverName(remote.label))
    }
    case 'clinic':
    case 'vault': {
      const site = serverName(mission === 'clinic' ? 'R&D' : 'HQ')
      return second === 2
        ? msg('One more breach of {0} will cut Luz off. Save credits to rez every layer you need.', site)
        : msg('Check the Runner’s breakers. Protect {0} with ice they can’t break yet.', site)
    }
    case 'photo':
      if (count >= 7) return 'Breach Archives while it holds at least 7 cards to recover the trials.'
      if (canInstall('marrow') && player.identity.id === 'esa_afontov_eco_insurrectionist')
        return 'Marrow deals core damage on install. Esa can turn that into two more cards in Archives.'
      if (can('play', 'chastushka'))
        return 'Play Chastushka if you can reach HQ. It can send four cards to Archives in one run.'
      return 'Trash assets you access or force the Corp to discard. Facedown cards count too.'
    case 'fraud':
      if (count >= 3) return 'You’ve traced Iara. Score any agenda to save the master tape.'
      if (can('play', 'oppo_research'))
        return 'Oppo Research gives at least two tags. Save it for your last action.'
      if (can('play', 'public_trail') && v.runner.credits < 8)
        return 'Try Public Trail. It gives a tag unless the Runner pays 8 credits.'
      return 'Removed tags still count. You can score before or after you finish tagging the Runner.'
    case 'envelopes':
      if (open) return msg('{0} has no ice. Save credits to trash any asset you access.', serverName(open.label))
      if (!targets.length)
        return 'No fresh targets. Look for agendas in HQ or R&D while the Corp opens another remote.'
      if (can('play', 'pinhole_threading'))
        return 'Try Pinhole Threading by way of an easier server. It can reach assets and upgrades behind ice.'
      return 'Run a remote with a gold diamond by its name. Steal or trash a card on access to cut the vendor’s connection.'
    case 'ballots':
      if (count === 1 && targets.length)
        return msg('Try scoring in {0}. The two orders need separate servers.', serverName(targets[0].label))
      return 'Score in two different remotes. One order ends Luz’s shift. The other puts Iara on duty.'
    case 'renew':
      if (!targets.length)
        return 'You’ve breached all three centrals. Steal the remaining points anywhere to erase the tape.'
      return msg('You still need to breach {0}. You can steal your points anywhere.',
        joinMessages(targets.map(s => serverName(s.label)), ', '))
    case 'seal':
      if (second === 2)
        return 'Another breach of Archives ends the mission. Check that you can afford to rez the ice there.'
      if (can('play', 'seamless_launch'))
        return 'Seamless Launch adds two advancement counters to a card installed on an earlier turn. Try it on an agenda.'
      return 'Start your next agenda early. Keep enough credits to defend Archives while you score.'
  }
}
