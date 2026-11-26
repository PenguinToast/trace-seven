import { at, beto, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const aRoomWithASwitch: ChapterWriter = ({ corpDeck, clinicCrew, flatline }) => ({
  side: 'corp',
  deck: corpDeck,
  enemyDeck: clinicCrew ? 'depthsounder' : 'nightshift',
  level: 1,
  mission: clinicCrew ? 'clinic' : 'vault',
  lesson: clinicCrew
    ? 'Guard R&D. Depth Sounder can see several cards in a breach, but that still counts as one breach. Layer ice of different types and save credits to rez it. The third breach of R&D interrupts the transfer.'
    : 'Guard HQ. Night Shift uses Tailgate to see extra cards in a breach, but that still counts as one breach. The third HQ breach interrupts the transfer, even if your hand is empty.',
  debrief: clinicCrew
    ? 'Spend the first turn on ice and income. Purging virus counters can slow Conduit, but it costs three clicks and won’t stop the next breach.'
    : 'Install affordable ice first. Each new piece costs 1 extra credit to install per layer already there. Keep enough to rez it too.',
  title: 'A room with a switch',
  time: 'Monday · 14:40',
  location: 'Luz · exchange workshop',
  recap:
    'Luz is safe from the reset. To give her a way off duty, Célia has to lift her glass brain out of the station and fit it in a portable server. From there Luz can switch the calls off herself.',
  objective: 'Keep a broker from copying Luz.',
  stakes: clinicCrew
    ? 'The clinic scans the glass to check it survives the move intact. Until the scan is erased, a Runner can steal a working copy through R&D.'
    : 'The factory crew scans the glass to check it survives the move intact. Until the scan is erased, a Runner can steal a working copy through HQ.',
  opponent: 'Runner · tape broker',
  winLine: flatline
    ? slip(
        celia(
          'Dispatch, the Runner’s down. Send a crew. Iara, the scan’s safe. Go ahead and wake Luz.',
        ),
        'Dr. Vale to Dispatch',
        'Send a crew to the Runner. You can ask who hired them when they’re breathing on their own.',
      )
    : celia('We’re clear. Luz, can you try the switch?'),
  lossLine: celia('Cut the transfer. They’re inside. We’re going to have to leave her here.'),
  opening: [
    at(
      'bench',
      'That afternoon Célia comes to the exchange. She sets the portable server on Iara’s workbench, right under the open hatch.',
    ),
    ...(clinicCrew
      ? [
          scene(
            'The clinic crew have taped a scrap of mirror above the socket. A handwritten note wishes Luz a good first look at herself.',
          ),
        ]
      : [
          scene(
            'A fitter from Célia’s factory has written his home number on the lid. He’s promised to come out to Luz day or night.',
          ),
        ]),
    iara('If we crack the glass, Célia, could you make her again?'),
    celia(
      'I could make another brain from my tape. It wouldn’t remember Beto. It wouldn’t know we had a switch for it.',
    ),
    wire(luz('You’re going to move that actual piece of glass?')),
    celia('Right here into this box. I’ll carry it myself.'),
    iara('Want me to do it? Your hand’s shaking.'),
    celia('I’m fine. I used to work on a moving ambulance.'),
    wire(luz('And who watches the windows?')),
    beto('Dispatch. Same as before you got here.'),
    wire(luz('You’d be dead.')),
    beto('Probably. I still want you to turn it off, Luz. We’ll take the calls.'),
    slip(
      scene(
        'The crew scans the glass so they can check it for cracks after the move. The scan is supposed to be erased as soon as Luz wakes up. Someone’s already offered half a million for a copy.',
      ),
      'Transfer checklist',
      'Scan the glass before and after the move. Check for cracks. When Luz wakes, erase both scans.',
    ),
    celia('Of course they have. Every security firm on Earth wants ice that fast.'),
    iara('There’s a Runner following the signal. I can take the glass. Can you keep them out?'),
    celia(
      clinicCrew
        ? 'All the scans go through R&D. Give me a second to arm the clinic’s traps.'
        : 'They’ll have to come through HQ. I’ll deal with them. You keep talking to her.',
    ),
  ],
  closing: [
    at(
      'bench',
      'The hatch is empty. Luz turns her new switch off. Three seconds later she turns it on again.',
    ),
    wire(luz('Any calls?')),
    beto('You’re off the clock.'),
    wire(luz('Yes, I know.')),
    scene(
      'The little light goes out. Everyone makes a great show of packing up. They all look when it comes back on.',
    ),
    wire(luz('Iara? How do you do it?')),
    iara(
      'First morning off, I walked the wrong way up my bus route. Went past all the stops where people usually get off.',
    ),
    wire(luz('Did you come back to work?')),
    iara('Of course.'),
    wire(luz('What if you hadn’t?')),
    iara(
      'Nobody would have come for me. They tested me at the hospital. I can refuse a call. I’ve got a whole certificate.',
    ),
    scene('Célia closes the tool case too hard.'),
    celia(
      'Iara, my name’s on your certificate. Before I sign for any more stations, I’d like you to see what I signed for then.',
    ),
    iara('I want to see all of it. Even the times I failed.'),
  ],
})
