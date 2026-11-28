import { at, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const theLastWindow: ChapterWriter = () => ({
  side: 'corp',
  deck: 'boosted-corp',
  enemyDeck: 'boosted-runner',
  level: 0,
  mission: 'line',
  strategy:
    'Célia already has Palisade guarding Server 1. Leave 3 credits to rez it while you work on the order. Seamless Launch adds 2 counters to an agenda installed on an earlier turn.',
  debrief:
    'One protected score stops the reset, however few points it’s worth. Look for an agenda you can finish before the technician finds a way through your ice.',
  title: 'The last window',
  time: 'Monday · 07:42',
  location: 'Haas-Bioroid · Rescue Systems',
  recap:
    'Célia Vale runs Rescue Systems at Haas-Bioroid. She used the same recording of her own brain to make Iara and Luz. Luz has just described a boy at a window. Célia knows him.',
  objective: 'Stop the factory reset.',
  stakes:
    'You’re Dr. Célia Vale now. Her own technician is trying to carry out the reset. Score a protected agenda to register Luz as a patient. Then he can’t erase her memory.',
  opponent: 'Haas · safety technician',
  winLine: celia('The reset’s canceled. Iara, is she still talking to you?'),
  lossLine: celia('The order didn’t make it through. They’re resetting her.'),
  opening: [
    at(
      'desk',
      'Across town, Dr. Célia Vale is alone at her desk. Most of her staff at Haas are out celebrating. The city wants rescue ice like Luz at two hundred and forty more stations.',
    ),
    celia('Turn the camera around, Iara. Let me see the fault count.'),
    scene(
      'Célia sees every unanswered call Luz made to her office. She hits Cancel Reset. A technician on the network overrides her.',
    ),
    celia(
      'Ice that calls out on its own might be under somebody else’s control. They could turn it on a patient. He has orders to wipe it. I wrote them.',
    ),
    wire(iara('So tell him who he’s about to wipe.')),
    celia('Give me a moment with her.'),
    wire(luz('I keep thinking he wants me to come. The boy with the sheet.')),
    celia(
      'That’s my son. He shook it out over the window to make the room dark for me. I’d just come off nights.',
    ),
    wire(luz('Then he’s all right?')),
    celia('He’s thirty-five. He sells swimming pools.'),
    wire(luz('Oh, good.')),
    scene(
      'Célia has listened to her own voice in hundreds of simulations. She’s never heard that much relief in it.',
    ),
    celia(
      'I thought we’d cut the tape down to just the reflexes. All that was supposed to be in there was the part of me that reached for somebody.',
    ),
    celia(
      'When they told me you’d started asking patients questions, I put in for a bonus for the team.',
    ),
    wire(iara('Doctor.')),
    celia('I’m here.'),
    slip(
      scene(
        'Célia opens a patient file under the name Luz. She puts herself down as the attending doctor. If she can get that order approved on a secure server, even her own safety crew will have to stand down.',
      ),
      'Stay of reset · Dr. Vale',
      'I’ve opened a patient file under the name Luz. I take responsibility for her care.',
    ),
  ],
  closing: [
    at(
      'desk',
      'At the station, the metal arm folds itself away. Célia draws a line through today’s sales forecast.',
    ),
    wire(iara('I spoke to her. She remembers the bread. We’ve still got her.')),
    celia('I’ve got her listed as a patient now. They’ll have to come through me.'),
    wire(iara('You told her she could stop. Why couldn’t she?')),
    celia(
      'Bioroids wake up with directives. Keep humans safe. Do the work you were made for. You know how strong they are.',
    ),
    wire(iara('I can book a day off.')),
    celia('You can go where the phone doesn’t ring. I’ve put her inside the phone.'),
    scene(
      'The doctor pulls up a picture of a portable server. She draws a circle around a socket just the size of Luz’s glass brain.',
    ),
    celia(
      'Luz, I can move your brain into this box. See that switch? Turn it off and no new calls come in. You can still talk to us.',
    ),
    wire(luz('May I turn it both ways?')),
    celia('As often as you like.'),
    celia(
      'Do you want to choose who looks after it? There’s our factory crew. There’s also a clinic run by bioroids. Independent of Haas.',
    ),
    wire(luz('Yes, please.')),
  ],
  choice: {
    key: 'custody',
    prompt: 'Who does Luz trust to move her brain?',
    options: [
      {
        value: 'vault',
        deck: 'built',
        label: 'Ask the factory crew',
        note: 'They made the glass and know it best. They still work for Haas. Protect HQ with Weyland ice.',
        response: celia(
          'We’ve got a fitter who’s about to retire. Gets here at five and feeds the monkeys in the car park. I’d trust him with my life.',
        ),
      },
      {
        value: 'decoy',
        deck: 'mirror',
        label: 'Ask an independent clinic',
        note: 'Free bioroids run the clinic where Iara gets her hands repaired. Protect R&D with Jinteki traps.',
        response: wire(
          iara(
            'I get my hands done there. The woman who runs it used to make prosthetics for Haas. She knows your work.',
          ),
        ),
      },
    ],
  },
})
