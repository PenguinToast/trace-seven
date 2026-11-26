import { cards } from '../catalog.ts'
import type { View } from '../types.ts'

// Only consult the viewing seat's snapshot. The advice follows mission
// progress after a rewind and also works with a substituted deck.
export function coach(v: View, n: number): string | undefined {
  if (v.winner || v.decision !== v.side || (!v.mission && n > 5)) return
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
    return 'Zahya pays 1 credit per card accessed on an HQ or R&D run, once per turn. Choose Yes unless you expect a bigger run this turn.'
  const [count, second] = v.mission?.progress ?? []
  const targets = v.servers.filter((s) => v.mission?.targets.includes(s.id))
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
    if (steal) return 'Steal the agenda. Reach ' + player.goal + ' points to win.'
    if (trash) return 'Check the trash cost. Keep enough credits for your next run.'
    if (v.run?.server === 'rd') return 'Run R&D again this turn and you’ll probably see the same top card.'
  }
  if (v.phase === 'movement' && can('jack-out'))
    return (v.run?.position ?? 0) > 1
      ? 'Approach the next ice, or jack out to end the run.'
      : 'No ice left. Approach the server to keep going.'
  if (v.phase === 'approach-ice' && !runner) {
    const ice = v.servers.flatMap((s) => s.ice).find((f) => f.uid === v.run?.ice)
    if (ice?.rezzed) return
    if (ice?.id === 'ping' && can('rez', 'ping'))
      return 'Rez Ping now. The Runner gets a tag even if they break its subroutine.'
    if (ice?.id && !can('rez', ice.id))
      return 'Facedown ice won’t stop the Runner. Save enough to rez it next time.'
    return 'Rez the ice now to turn it on. It stays on for future runs.'
  }
  if (v.phase === 'encounter-ice' && runner) {
    const ice = v.servers.flatMap((s) => s.ice).find((c) => c.uid === v.run?.ice)
    if (ice?.subs?.every((s) => s.broken)) return 'No subroutines left to fire. Continue past this ice.'
    if (can('dynamic-ability'))
      return 'Break all boosts strength and breaks every subroutine. Inspect the breaker (ⓘ) to choose which ones to break.'
    if (can('runner-ability') && ice?.id === 'bran_1_0')
      return 'Brân lets you lose 1 click per subroutine. Break both copies of End the run.'
    if (ice?.id === 'palisade' && n === 1)
      return 'Palisade will end this run. Install Cleaver and keep a credit to break the barrier next time.'
    if (ice?.id === 'whitespace' && n === 2)
      return 'Whitespace can take 3 credits and end the run. Install Unity and keep 2 credits for Break all.'
    return 'Unbroken subroutines fire from top to bottom. Match your breaker to the ice type.'
  }
  if (v.phase === 'start-window' && n <= 4) return 'Pass when you’re ready for the turn to begin.'
  if (v.phase === 'choice' && v.actions.some(a => a.discardCount))
    return runner
      ? 'Keep a breaker for each ice type you’ve seen. Extra copies can go.'
      : 'Normal discards go facedown. Keep agendas if you can. The Runner can steal them from Archives.'
  if (mission === 'terms' && optional('conduit'))
    return 'Choose Yes for an extra card on your next Conduit run.'
  if (v.phase !== 'action' || v.active !== v.side) return
  if (can('score')) {
    if (mission === 'line') return 'Check that ice protects the agenda, then score it for free.'
    if (mission === 'ballots' && count === 1)
      return 'Score the second agenda in a different remote to complete the shift change.'
    return 'Score your agenda before ending the turn. It costs no click.'
  }
  if (mission === 'license' && second && player.points >= 2 && !player.tags)
    return 'End your turn with no tags to reach Dr. Vale without exposing the voice.'
  if (!player.clicks)
    return 'Out of clicks. End your turn and discard down to ' + player.handSize + ' cards if needed.'
  if (v.turn === 1 && can('play', economy))
    return 'Select ' + cards[economy].title + ' in your hand while you have 5 credits. It pays 9.'
  if (runner && can('remove-tag'))
    return 'Tags let the Corp trash your resources. You can spend a click and 2 credits to remove one.'
  if (mission === 'license' && player.hand.length < 4 && can('draw'))
    return 'This Corp can tag you and deal 4 damage. End your turn with at least 4 cards in hand to survive it.'
  if (runner && player.hand.length <= 1 && can('draw'))
    return 'Draw before running. You lose if damage exceeds the cards in your hand.'
  const open = targets.find((s) => !s.ice.length)
  if (!mission && !runner && can('advance'))
    return 'Select your agenda to advance it for 1 click and 1 credit per counter. Score it for free when ready.'
  if (
    !mission &&
    runner &&
    player.hand.length <= 2 &&
    v.servers.some((s) => s.root.some((f) => f.advancement))
  )
    return 'An advanced card could be an ambush. Draw before checking it. A Cipher deals 2 net damage plus 1 per counter.'
  switch (mission) {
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
      return installed('conduit')
        ? 'Select Conduit in your rig to run R&D. Each virus counter lets you access an extra card.'
        : 'Select R&D to run it. One breach per round counts, even without Conduit.'
    case 'license':
      if (player.tags) return 'Keep a click for each tag. Earn 2 credits to remove one.'
      if (!second && player.points >= 2)
        return 'Breach HQ this turn. Leave time to shake a tag before you end the turn.'
      if (canInstall('docklands_pass'))
        return 'Docklands Pass gives you a second card on your first HQ breach each turn.'
      return 'Steal 2 points from any server. You can collect them on different turns.'
    case 'line':
      if (can('advance'))
        return 'Select the agenda behind ice to advance it. Save 3 credits if Palisade is still facedown.'
      return 'Select an agenda in hand, then the remote protected by ice. Score there to win.'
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
      return 'Run a remote marked ◆. Steal or trash a card on access to cut the vendor’s connection.'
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
