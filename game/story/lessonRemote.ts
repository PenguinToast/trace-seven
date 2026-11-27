import type { Lesson } from './lessons.ts'
import { stepsFor, access, spotlight } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

// Two runs on the same remote. The first reveals the ice. The second
// denies three payouts. The player decides what to do about the next install.
export const runnerGame: Lesson = {
  seed: 'remote-3937',
  steps: [
    corp('keep'),
    spotlight('points', runner(
      'Race the Corp for agendas',
      'With starter decks, the first to 6 agenda points wins. You can redraw your hand once. Keep this one for Sure Gamble and Cleaver.',
      'keep',
    )),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'new'),
    corp('play', 'nico_campaign', 'remote1'),
    corp('rez', 'nico_campaign'),
    corp('end-turn'),
    runner(
      'Look at Server 1',
      'The Corp built a new server, called a remote. The space behind the ice is its root. The Corp can hide an agenda there. Play Sure Gamble to fund an attack.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Find out what guards it',
      'The Corp rezzed an asset in the root. Nico Campaign will pay the Corp 3 credits each turn for 3 turns. Run Server 1 to make the Corp defend that income.',
      'run',
      undefined,
      'remote1',
    ),
    corp('rez', 'palisade'),
    runner(
      'Let Palisade stop you',
      'The Corp paid 3 credits to rez Palisade. You have no breaker installed. Choose Let 1 subroutine fire. That ends the run. You still have 2 clicks.',
      'continue',
    ),
    runner(
      'Now you know what to bring',
      'That run cost you a click, but you made the Corp spend money and reveal a barrier. Install Cleaver for 3 credits.',
      'play',
      'cleaver',
    ),
    runner(
      'Go back for Nico Campaign',
      'Palisade stays rezzed, so the Corp won’t have to pay again. With 6 credits and 1 click left, run Server 1 again.',
      'run',
      undefined,
      'remote1',
    ),
    runner(
      'Match the ice’s strength',
      'Palisade has 4 strength on a remote. Cleaver needs at least 4. Use Break all to pay 2 credits to boost Cleaver from 3 to 4, then 1 to break the subroutine.',
      'dynamic-ability',
      'cleaver',
    ),
    runner(
      'Get into the root',
      'Cleaver’s boost lasts only for that encounter. Choose Approach Server 1. When you breach a remote, you access the cards in its root.',
      'continue',
    ),
    runner(
      'Pay 2 to deny the Corp 9',
      'Choose Trash to pay 2 credits and send Nico Campaign to Archives. You get no points for trashing an asset, but the Corp loses all 3 payouts.',
      access('nico_campaign', 'trash'),
    ),
    runner(
      'Watch what goes behind Palisade',
      'End your turn. The Corp can now install an agenda here and add advancement counters. Once it has enough, the Corp can score it. Agendas never rez.',
      'end-turn',
    ),
    corp('play', 'whitespace', 'hq'),
    corp('play', 'offworld_office', 'remote1'),
    corp('advance', 'offworld_office'),
    corp('end-turn'),
    runner(
      'An agenda or a trap?',
      'You see 1 advancement counter. The card could be Urtica Cipher, a trap that would deal 3 damage on access even while facedown. Install Telework Contract for 1 credit.',
      'play',
      'telework_contract',
    ),
    spotlight('hand', runner(
      'Your grip keeps you alive',
      'Damage trashes random cards from your hand. With 2 cards, 3 damage makes you flatline (lose). Take 3 credits from Telework. Then it’s your call. Draw before risking Server 1, or try R&D.',
      'ability',
      'telework_contract',
    )),
  ],
}
