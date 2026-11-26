import { at, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const theLastWindow: ChapterWriter = () => ({
  side: 'corp',
  deck: 'boosted-corp',
  enemyDeck: 'boosted-runner',
  level: 0,
  mission: 'line',
  lesson:
    'As Corp, draw at turn start and take three clicks. Play Hedge Fund. Install Offworld Office facedown in the remote behind Palisade. Each basic advance costs a click and 1 credit. At four counters, score it for free.',
  debrief:
    'Save 3 credits to rez Palisade when the Runner approaches. It gets +2 strength at a remote. Seamless Launch can place two counters if you installed the agenda on an earlier turn.',
  title: 'The last window',
  time: 'Monday · 07:42',
  location: 'Haas-Bioroid · Rescue Systems',
  recap:
    'Célia Vale runs Rescue Systems at Haas-Bioroid. A recording of her brain went into Iara, then into the ice. Luz has just described a boy at a window. Célia knows him.',
  objective: 'Stop the factory reset.',
  stakes:
    'Célia’s safety crew thinks the ice has been hacked. She has to put Luz under her care and get the order approved where the technician can’t revoke it.',
  opponent: 'HB · maintenance tech',
  winLine: celia('The reset’s canceled. Iara, is she still talking to you?'),
  lossLine: celia('The order didn’t make it through. They’re resetting her.'),
  opening: [
    at(
      'desk',
      'On Célia’s side of the call, most of the office is out celebrating. The city wants to order rescue ice for two hundred and forty stations.',
    ),
    celia('Turn the camera around, Iara. Let me see the fault count.'),
    scene(
      'Célia sees every unanswered call Luz made to her office. She hits Cancel Reset. A technician on the network overrides her.',
    ),
    celia(
      'He’s following the safety manual. Ice that tries to leave its station is ice somebody could turn on a patient.',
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
    celia('Somebody would have to get past me to reset her now.'),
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
      'Luz, the calls come in through a switch. Turn it off, you can still hear us. You’re just off duty.',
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
    prompt: 'Luz, who do you want to look after your new server?',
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
