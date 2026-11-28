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
    corp('end-turn'),
    runner(
      'Look at Server 1',
      'The Corp built a new server, called a remote. The space behind the ice is its root. The Corp can hide an agenda there. Play Sure Gamble to fund an attack.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Find out what guards it',
      'Run Server 1. When you approach the ice, the Corp can pay to rez it. If they leave it facedown, you pass it for free.',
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
      'Go back to Server 1',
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
    corp('continue'),
    runner(
      'Pay 2 to deny the Corp 9',
      'Nico Campaign pays 3 credits at the start of 3 Corp turns. Waiting to rez it keeps it hidden and saves the Corp 2 credits if you trash it first. Choose Trash to pay 2 credits and send it to Archives.',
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
      'That facedown card could be Urtica Cipher. With 1 counter it deals 3 damage on access, even if you have no tags. Install Telework Contract, a resource, for 1 credit.',
      'play',
      'telework_contract',
    ),
    spotlight('hand', runner(
      'Your next run is up to you',
      'Damage trashes 1 random card per point. With 2 cards, 3 damage means you flatline (lose). Take 3 credits from Telework Contract. Then draw 1 before risking Server 1, or run R&D.',
      'ability',
      'telework_contract',
    )),
  ],
}
