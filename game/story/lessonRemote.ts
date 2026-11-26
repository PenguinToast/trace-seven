import type { Lesson } from './lessons.ts'
import { stepsFor, access } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

// Two runs on the same remote. The first reveals the ice. The second
// denies three payouts. The player decides what to do about the next install.
export const runnerGame: Lesson = {
  seed: 'remote-3937',
  steps: [
    corp('keep'),
    runner(
      'Play for points',
      'This time, race the Corp for agendas. With these smaller starter decks the first to 6 agenda points wins. Standard games go to 7. Choose Keep hand.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'new'),
    corp('play', 'nico_campaign', 'remote1'),
    corp('rez', 'nico_campaign'),
    corp('end-turn'),
    runner(
      'Spot the new server',
      'Server 1 is a remote the Corp built. Behind its ice is a space called the root, where the Corp can hide an agenda. Play Sure Gamble to reach 9 credits.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Scout the remote',
      'The Corp paid 2 credits to rez Nico Campaign. This asset is now faceup. It pays 3 credits a turn for 3 turns. Its ice is still facedown. Run Server 1 to find out what guards it.',
      'run',
      undefined,
      'remote1',
    ),
    corp('rez', 'palisade'),
    runner(
      'Let the ice stop you',
      'The Corp paid 3 credits to rez Palisade, a barrier. You have no breaker installed. Choose Let 1 subroutine fire. The run ends, but you still have 2 clicks.',
      'continue',
    ),
    runner(
      'Bring the right breaker',
      'Scouting cost you a click and made the Corp spend money. Palisade stays faceup and active. Install Cleaver, a fracter, for 3 credits to break the barrier.',
      'play',
      'cleaver',
    ),
    runner(
      'Run the same server again',
      'Run Server 1 with your last click. The Corp doesn’t have to pay again. You have 6 credits. Budget 3 to pass Palisade and 2 to trash Nico Campaign.',
      'run',
      undefined,
      'remote1',
    ),
    runner(
      'Match the ice’s strength',
      'Palisade has 4 strength on a remote. Cleaver has 3. Use Break all. It pays 2 credits to boost Cleaver to 4 for this encounter, then 1 to break the subroutine.',
      'dynamic-ability',
      'cleaver',
    ),
    runner(
      'Reach the asset',
      'Choose Approach Server 1. Breaching a remote lets you access the cards in its root. Here you’ll find Nico Campaign.',
      'continue',
    ),
    runner(
      'Cut off the Corp’s income',
      'You could leave this asset alone. Instead, pay its 2-credit trash cost to send it to Archives. You get no points, but all 9 credits on Nico Campaign are gone.',
      access('nico_campaign', 'trash'),
    ),
    runner(
      'Watch the empty root',
      'End your turn. The Corp can put a new card behind Palisade. Watch for advancement counters. The Corp builds them up on a facedown agenda, then scores it without rezzing it.',
      'end-turn',
    ),
    corp('play', 'whitespace', 'hq'),
    corp('play', 'offworld_office', 'remote1'),
    corp('advance', 'offworld_office'),
    corp('end-turn'),
    runner(
      'Agenda or ambush?',
      'You can see 1 advancement counter, but the card is hidden. An ambush like Urtica Cipher could deal 3 damage on access even while unrezzed. Install Telework Contract for 1 credit.',
      'play',
      'telework_contract',
    ),
    runner(
      'Prepare for damage',
      'Damage trashes 1 random card per point. With only 2 cards, 3 damage means you flatline (lose). Take 3 credits from Telework. Then it’s your call. Draw before risking Server 1, or try R&D.',
      'ability',
      'telework_contract',
    ),
  ],
}
