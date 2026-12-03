import { central } from '../engine/state.ts'
import { cards } from '../catalog.ts'
import type { Server, View } from '../types.ts'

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
        return cards[card.id].title + ' needs ' + left + (left === 1 ? ' more counter.' : ' more counters.') +
          ' Each advance costs 1 click and 1 credit. If you can’t finish this turn, save enough to rez the ice protecting it.'
    }
  }
  if (v.actions.some(a => a.kind === 'advance' && a.id === 'urtica_cipher'))
    return 'A counter on Urtica Cipher makes it look like an agenda. You can leave it facedown. If the Runner accesses it here, they take 2 damage plus 1 per counter.'
}

// Only consult the viewing seat's snapshot. The advice follows mission
// progress after a rewind and also works with a substituted deck.
export function coach(v: View): string | undefined {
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
      return 'Keep this hand for ' + cards[economy].title + '. Pay 5 credits to gain 9.'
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
    const cost = rez.creditCost == null ? '' : ' for ' + rez.creditCost + (rez.creditCost === 1 ? ' credit' : ' credits')
    return 'Select the ice to rez it' + cost + '. It turns faceup and stays active. Leave unrezzed keeps it hidden and lets the Runner past this time.'
  }
  if (v.phase === 'encounter-ice' && runner) {
    if (ice?.subs?.every((s) => s.broken || s.fired)) return 'No subroutines left to fire. Continue past this ice.'
    if (can('dynamic-ability'))
      return ice?.subs && ice.subs.length > 1
        ? 'Break all pays for any strength boost and every break. To break just some, select those lines and confirm. The rest fire from top to bottom.'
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
  if (mission === 'receipt' && canInstall('cleaver') && targets.some(s => s.ice.some(f => f.id === 'palisade')))
    return 'Install Cleaver for 3 credits. Save 1 more to get past Palisade.'
  if (v.turn === 1 && can('play', economy))
    return 'Select ' + cards[economy].title + ' in your hand while you have 5 credits. It pays 9.'
  if (runner && can('remove-tag'))
    return 'Tags let the Corp trash your resources. You can spend a click and 2 credits to remove one.'
  if (mission === 'license' && player.hand.length < 4 && can('draw'))
    return 'This Corp can tag you and deal 4 damage. End your turn with at least 4 cards in hand to survive it.'
  if (!mission && runner && can('draw')) {
    const risk = v.servers.find(s => player.hand.length < ambushDamage(s))
    if (risk)
      return risk.label + ' could hide Urtica Cipher. To survive it, reach the card with at least ' + ambushDamage(risk) +
        ' cards in hand. Draw first or try another server.'
  }
  if (runner && player.hand.length <= 1 && can('draw'))
    return 'Draw before running. Damage trashes cards at random. If it exceeds the cards in your grip, you flatline and lose.'
  if (!mission) {
    if (!runner && can('play', 'end_of_the_line') && v.runner.hand.length < 4)
      return 'The Runner is tagged and has fewer than 4 cards. Play End of the Line for 4 damage.'
    if (!runner) return starterCorp(v)
    const target = v.servers.find(s => ambushDamage(s) > 2 && v.actions.some(a => a.kind === 'run' && a.server === s.id))
    if (target)
      return 'The Corp may be close to scoring in ' + target.label + '. Can you pay to get past the ice? Keep at least ' + ambushDamage(target) + ' cards in hand in case it’s Urtica Cipher.'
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
      if (!open && !installed('cleaver')) {
        if (canInstall('cleaver')) return 'Install Cleaver to break barriers on your way into Archives.'
        if (inHand('cleaver'))
          return 'Gain credits. Cleaver costs 3 to install. Save 1 more to get past Palisade.'
        return 'Draw to find Cleaver. It can break the barrier protecting Archives.'
      }
      if (!open && player.credits < 1)
        return 'Gain 1 credit to pay for Cleaver’s Break all, then run Archives.'
      return 'Select Archives to run it. Getting inside counts even if the discard pile is empty.'
    case 'terms':
      if (second)
        return 'You got into R&D this turn. Draw or earn credits before you try again next turn.'
      if (!open && !installed('unity')) {
        if (canInstall('unity')) return 'Install Unity. It can break code gates such as Whitespace.'
        if (inHand('unity')) return 'Gain credits to install Unity for 3. Save 2 more for Whitespace.'
        return 'Draw to find Unity. It can break the code gate protecting R&D.'
      }
      if (canInstall('conduit') && player.credits >= 6 && player.clicks >= 2)
        return 'Install Conduit for 4 credits, then use it to run R&D. Keep 2 credits for Unity.'
      if (!open && player.credits < 2)
        return 'Gain 1 credit per click. You need 2 for Unity to break Whitespace.'
      const conduit = v.rig.find(f => f.id === 'conduit')
      if (conduit) {
        const counters = conduit.counters?.virus ?? 0
        return 'Select Conduit in your rig to run R&D. X is ' + counters +
          ' now. At breach, access the top card plus ' + counters + ' more. You keep the counters.'
      }
      return 'Select R&D to run it. One breach per round counts, even without Conduit.'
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
      if (!remote.ice.length) return 'Install ice in front of ' + remote.label + ' before you score. To finish this goal, the agenda needs ice in front of it when you score.'
      if (!player.credits) return 'Gain credits. Each advancement costs 1 click and 1 credit.'
      return 'Select the agenda in ' + remote.label + ' to advance it. Keep enough credits to rez your ice.'
    }
    case 'clinic':
    case 'vault': {
      const site = mission === 'clinic' ? 'R&D' : 'HQ'
      return second === 2
        ? 'One more breach of ' + site + ' will cut Luz off. Save credits to rez every layer you need.'
        : 'Check the Runner’s breakers. Protect ' + site + ' with ice they can’t break yet.'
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
      if (open) return open.label + ' has no ice. Keep money for the trash cost if you find an asset.'
      if (!targets.length)
        return 'No fresh targets. Look for agendas in HQ or R&D while the Corp opens another remote.'
      if (can('play', 'pinhole_threading'))
        return 'Try Pinhole Threading by way of an easier server. It can reach assets and upgrades behind ice.'
      return 'Run a remote with a gold diamond by its name. Steal or trash a card on access to cut the vendor’s connection.'
    case 'ballots':
      if (count === 1 && targets.length)
        return 'Try scoring in ' + targets[0].label + '. The two orders need separate servers.'
      return 'Score in two different remotes. One order ends Luz’s shift. The other puts Iara on duty.'
    case 'renew':
      if (!targets.length)
        return 'You’ve breached all three centrals. Steal the remaining points anywhere to erase the tape.'
      return (
        'You still need to breach ' +
        targets.map((s) => s.label).join(', ') +
        '. You can steal your points anywhere.'
      )
    case 'seal':
      if (second === 2)
        return 'Another breach of Archives ends the mission. Check that you can afford to rez the ice there.'
      if (can('play', 'seamless_launch'))
        return 'Seamless Launch adds two counters to a card installed on an earlier turn. Try it on an agenda.'
      return 'Start your next agenda early. Keep enough credits to defend Archives while you score.'
  }
}
