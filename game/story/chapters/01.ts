import { at, beto, iara, recorded, scene, slip, unknown, type ChapterWriter } from '../script.ts'

export const wrongMedic: ChapterWriter = () => ({
  side: 'runner',
  deck: 'boosted-runner',
  enemyDeck: 'boosted-corp',
  level: 0,
  mission: 'receipt',
  strategy:
    'Dispatch already has ice on Archives. If HQ is open, Iara can get the call number and save her credits for the recording.',
  debrief:
    'You only need the call number once. If ice stops you at Archives, you can come back on a later turn with a matching breaker.',
  title: 'Wrong medic',
  time: 'Monday · 05:12',
  location: 'São Paulo · ambulance 19',
  recap:
    'São Paulo. Iara and Beto work nights on ambulance 19. Iara is a bioroid, a person built in a factory. This morning her partner’s fresh out of the hospital and looking for her.',
  objective: 'Recover Beto’s emergency call.',
  stakes:
    'Beto heard Iara’s voice. She was at home. HQ has the call number. Archives has the audio.',
  opponent: 'Dispatch',
  winLine: iara('Got it. Beto, tell me when to press play.'),
  lossLine: iara('Dispatch locked me out.'),
  opening: [
    at(
      'radio',
      'Five in the morning in São Paulo. Iara is a paramedic. She’s a bioroid, a person built in a factory. The man bringing her coffee is Beto, her partner on ambulance nineteen.',
    ),
    scene(
      'Last night Beto was flying a rescue drone with his mind. When it hit a power line, the shock came right through the socket behind his ear. For an hour he couldn’t feel his legs.',
    ),
    beto('Take the good one. I spilled half of mine.'),
    iara('You know I can’t drink that.'),
    beto('I know you like to hold it.'),
    scene('She cups it in both hands. Steam beads on the metal at her wrists.'),
    beto('Look, I’ve been trying to say thank you since they let me out.'),
    iara('What for?'),
    beto('For staying on the line with me. After I lost the drone.'),
    beto('I could hear you even after I couldn’t see.'),
    iara('Beto, I was home asleep. I only heard about the accident when the hospital called.'),
    beto('You made me pick a window. In a block of flats. You asked me who’d be up so late.'),
    iara('What did you say?'),
    beto(
      'A baker. You made me tell you what he was making. We got a whole tray out of the oven before the medics got to me.',
    ),
    scene(
      'Iara sets the cup down. That’s her game. Eight years on an ambulance, and it still works. Get somebody talking about a stranger in a lit window and you can keep them awake all the way to the hospital.',
    ),
    iara('Who does Dispatch say took the call?'),
    beto('Nobody. They lost me at nine fourteen. But I could hear her right up until they unplugged me.'),
    iara('Your headset keeps recording even when Dispatch loses you. They get the file when you turn it in. Did you ask?'),
    beto('They threw it out. Failed call.'),
    beto('Iara, the last thing I heard was her asking me to keep talking. She must think I died.'),
    iara('Pass me the long cable.'),
    scene(
      'Iara plugs in. She’s a Runner. She knows how to break into a network. This morning it’s the one she works for.',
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
      'A medic disconnects Beto. The headset, lying on the pavement, goes right on recording.',
    ),
    recorded(unknown('Hello? Did he get to the hospital?')),
    scene('One minute of dead air. Two.'),
    recorded(unknown('When somebody gets a minute, could you tell me?')),
    slip(
      iara(
        'There’s an address here, Beto. Her end of the call came from the roof of Luz train station. That’s two blocks away.',
      ),
      'Call log · Sunday · 21:14',
      'Return address  ·  Luz station  ·  rooftop relay',
    ),
    beto('She’s been waiting all night. Come on.'),
    iara('When I get us through, do you want to speak to her first? Or shall I?'),
  ],
  choice: {
    key: 'contact',
    prompt: 'When you reach her, who speaks first?',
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
