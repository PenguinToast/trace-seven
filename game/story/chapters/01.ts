import { at, beto, iara, recorded, scene, slip, unknown, type ChapterWriter } from '../script.ts'

export const wrongMedic: ChapterWriter = () => ({
  side: 'runner',
  deck: 'boosted-runner',
  enemyDeck: 'boosted-corp',
  level: 0,
  mission: 'receipt',
  lesson:
    'The Corp goes first. On your turn, play Sure Gamble for money. Spend one of your four actions (clicks) to run HQ, the Corp’s hand. Get past its defenses and you breach it. Then visit Archives, the Corp’s discard pile.',
  debrief:
    'Install Cleaver before you run Archives. If the Corp turns Palisade faceup, Cleaver can break its “End the run” subroutine for 1 credit at Archives.',
  title: 'Wrong medic',
  time: 'Monday · 05:12',
  location: 'São Paulo · ambulance 19',
  recap:
    'São Paulo. Iara and Beto work nights on ambulance 19. Iara is a bioroid, a person built in a factory. This morning her partner’s fresh out of the hospital and looking for her.',
  objective: 'Find out who stayed on the line with Beto.',
  stakes:
    'Beto swears it was Iara. She had the night off. Dispatch has thrown the recording away, but the call number in HQ will let her find it in Archives.',
  opponent: 'Dispatch',
  winLine: iara('Got it. Beto, tell me when to press play.'),
  lossLine: iara('Dispatch locked me out.'),
  opening: [
    at(
      'radio',
      'Beto can move both legs again. He climbs into the parked ambulance with two little coffees. Iara, his partner, is scrubbing blood out of the seams of the seat.',
    ),
    beto('Take the good one. I spilled half of mine.'),
    iara('You know I can’t drink that.'),
    beto('I know you like to hold it.'),
    scene('She cups it in both hands. Steam beads on the metal at her wrists.'),
    beto('Look, I’ve been trying to say thank you since they let me out.'),
    iara('What for?'),
    beto('For staying on the line with me. After I lost the drone.'),
    scene(
      'Last night a rescue drone hit a power line. Beto was flying it through a socket behind his ear. The surge put him in the hospital.',
    ),
    beto('I could hear you even after I couldn’t see.'),
    iara('Beto. I was off last night.'),
    beto('You made me pick a window. In a block of flats. You asked me who’d be up so late.'),
    iara('What did you say?'),
    beto(
      'A baker. You made me tell you what he was making. We got a whole tray out of the oven before the medics got to me.',
    ),
    scene(
      'Iara sets down her cup. She’s a bioroid. Eight years ago she walked out of a factory here in São Paulo and went to work on an ambulance. She knew the window game on her first night out.',
    ),
    iara('Who does Dispatch say took the call?'),
    beto('Nobody. Says my connection died at three fourteen.'),
    iara('Pass me the long cable.'),
    scene(
      'Off duty, Iara breaks into computer systems. Runners like her can get at calls even Dispatch has thrown away.',
    ),
    iara(
      'HQ has the call number. That’ll get us the recording in Archives. All right if I listen with you?',
    ),
    beto('Please.'),
  ],
  closing: [
    at(
      'radio',
      'Beto presses play himself. Under the siren, he’s singing the menu of the bakery where his father used to work.',
    ),
    recorded(
      beto(
        'And the pão doce. Little plaits. Sugar on top. If we could sell those by weight we’d be rich.',
      ),
    ),
    scene('A woman laughs. The sound catches twice in her throat, exactly where it catches in Iara’s.'),
    beto('You hear it too.'),
    iara('I do.'),
    scene(
      'On the recording, a medic unplugs Beto’s rig. Long after he’s gone, the woman keeps talking.',
    ),
    recorded(unknown('Hello? Did he get to the hospital?')),
    scene('One minute of dead air. Two.'),
    recorded(unknown('When somebody gets a minute, could you tell me?')),
    slip(
      iara(
        'Beto, there’s a return address on the recording. The exchange on the roof of Luz station. We could walk it.',
      ),
      'Call log · 03:14',
      'Return address  ·  exchange 019  ·  Luz station',
    ),
    beto('She’s been sitting there two hours wondering if I made it. Come on.'),
    iara('When I get us through, do you want to speak to her first? Or shall I?'),
  ],
  choice: {
    key: 'contact',
    prompt: 'Who should answer the woman on the recording?',
    options: [
      {
        value: 'beto',
        portrait: 'Beto',
        label: 'Let Beto answer her',
        note: 'She’s been waiting to hear what became of her patient.',
        response: beto('Give me a minute. Want to sound like myself.'),
      },
      {
        value: 'iara',
        portrait: 'Iara',
        label: 'Have Iara introduce herself',
        note: 'Let the stranger hear another woman with her voice.',
        response: iara('I’ll tell her you’re safe. Then I’ll ask her where she learned the game.'),
      },
    ],
  },
})
