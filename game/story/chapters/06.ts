import { at, beto, celia, iara, luz, recorded, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const theSeventhCall: ChapterWriter = () => ({
  side: 'runner',
  deck: 'snowmelt',
  enemyDeck: 'mirror',
  level: 1,
  mission: 'photo',
  lesson:
    'Sabotage forces the Corp to trash cards from HQ or R&D. The first time each turn you take core damage, Esa can draw a card and sabotage 2. Breach Archives once there are seven cards there. Facedown cards count.',
  debrief:
    'Install Marrow to trigger Esa. Then try Chastushka on HQ for sabotage 4. Draw up before taking damage. Each point of core damage reduces your hand limit by 1 for the rest of the game.',
  title: 'The seventh call',
  time: 'Wednesday · 16:28',
  location: 'Jinteki · neurology clinic',
  recap:
    'Luz’s first break lasted three seconds. She wants to know how Iara learned to say no to a call. There’s a certificate saying she can, signed when Iara was a week old.',
  objective: 'See what it took for Iara to pass.',
  stakes:
    'The clinic kept all seven attempts at the same test. Before Jinteki deletes them, Iara can use Beto’s sabotage rig to force the recordings into Archives and retrieve them there.',
  opponent: 'Jinteki · neurological records',
  winLine: iara('They kept the sound. You can hear me breathing.'),
  lossLine: iara('I can’t put it back together. There’s a whole day missing.'),
  opening: [
    at(
      'clinic',
      'Wednesday afternoon. Iara finds Beto at the Jinteki clinic where they tested her eight years ago. There’s something his hand won’t do since the accident.',
    ),
    beto('Look, they make me thread these beads. Fifty in a minute and they let me drive again.'),
    iara('How many did you get?'),
    beto('Forty-nine. Every time. Just that little twist at the end.'),
    scene(
      'He lays the string across Iara’s hand. She takes the last bead between two steel fingers and slides it home.',
    ),
    beto('This is where you did your test, right?'),
    iara('Upstairs. A week after they made me. They set up a whole accident for me on the Net.'),
    beto('What did you have to do?'),
    iara('Decline the call. They wanted to show I could choose to work.'),
    scene(
      'Iara has brought Luz in the portable server. From it comes the sound of a train arriving. Luz plays it sometimes when she’s thinking.',
    ),
    wire(luz('Will you show me?')),
    iara(
      'That’s why we’re here. Célia tried to get us the raw sessions. Jinteki’s marked them for deletion.',
    ),
    beto('The doctor gets to keep the score and they throw the rest away. You want a hand?'),
    scene('Beto slides a battered sabotage rig out of his overnight bag. Iara raises an eyebrow.'),
    beto(
      'I’ve got a life away from you. Listen. There are seven sessions. Push the whole lot into Archives and grab them there.',
    ),
    iara('Nobody watches these without asking, all right? You two can stay.'),
  ],
  closing: [
    at(
      'windows',
      'They play the first of seven recordings. Same kitchen each time. Same man lying face down among his groceries. Iara’s a week old.',
    ),
    recorded(iara('I know you’re an actor. I know you’re all right.')),
    scene('The man taps the floor once. Iara takes the call.'),
    slip(
      scene(
        'On the sixth attempt she gets as far as the lift. She can still hear his ring hitting the tile. She runs back.',
      ),
      'Clinic log · trial 6 of 7',
      'No refusals. If she fails the last trial, return her to the factory.',
    ),
    wire(luz('Do you want to stop watching?')),
    iara('I want you to see the last one.'),
    scene(
      'One try left before they send her back to the factory. This time a second medic kneels down on the kitchen tiles. It’s Dr. Célia Vale.',
    ),
    recorded(celia('I’ve got him. You can go.')),
    slip(
      scene('Iara goes. The clinic stamps a green PASS across her back.'),
      'Iara · discharge certificate',
      'Able to decline work. Fit for independent duty. Signed, Dr. Célia Vale.',
    ),
    iara('Eight years. I tell people I walked away.'),
    wire(luz('You did.')),
    iara('I handed him over. That was the only way I could leave.'),
    at(
      'clinic',
      'Beto gets Célia on the phone. She listens with her eyes closed.',
      'Jinteki · neurology clinic',
      'Wednesday · 18:05',
    ),
    wire(celia('I remember the way you turned him so he could see me coming.')),
    iara('You let them call that a choice.'),
    wire(
      celia(
        'You were a week old. You’d handed a patient over in better shape than I ever did at twenty. I was so proud of you.',
      ),
    ),
    wire(
      celia(
        'I signed so you could walk out of there. Later on they put that test result in a sales brochure. I let them.',
      ),
    ),
    iara('Is that still what you’re going to tell the city? That everyone you make can say no?'),
    wire(celia('No. I’ll tell them to put two of you at every station and pay for a second shift.')),
    iara('You’re still going to make more of us.'),
    wire(celia('Look across the bed at Beto. Yes. If I can.')),
    scene('Iara holds up the string of fifty beads. Beto takes the last one off again.'),
    beto('Let me have another try.'),
  ],
})
