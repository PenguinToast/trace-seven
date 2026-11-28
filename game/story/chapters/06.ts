import { at, beto, celia, iara, luz, recorded, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const theSeventhCall: ChapterWriter = () => ({
  side: 'runner',
  deck: 'snowmelt',
  enemyDeck: 'mirror',
  level: 1,
  mission: 'photo',
  strategy:
    'Beto’s rig can fill Archives fast. The core damage from installing Marrow can trigger Esâ’s sabotage. A successful Chastushka run on HQ sends four more cards there.',
  debrief:
    'Jinteki can hurt you on the way in. Draw a few cards before you run Archives, even if you already have all seven recordings there.',
  title: 'The seventh call',
  time: 'Wednesday · 16:28',
  location: 'Jinteki · neurology clinic',
  recap:
    'Luz’s first break lasted three seconds. She wants to know how Iara learned to say no to a call. There’s a certificate saying she can, signed when Iara was a week old.',
  objective: 'Recover Iara’s seven tests.',
  stakes:
    'Iara passed the test on her seventh try. Célia wants her to see what changed. Use Beto’s rig to send cards to Archives, where Iara can read all seven records together.',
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
    iara('Leave a patient without helping him. If I could do that, they’d let me work on a real ambulance. If I couldn’t, I’d go back to the factory.'),
    scene(
      'Iara has brought Luz in the portable server. From it comes the sound of a train arriving. Luz plays it sometimes when she’s thinking.',
    ),
    wire(luz('Will you show me?')),
    iara(
      'I’ve been asking since Monday. Jinteki says the recordings belong to the clinic. I can have another copy of my certificate.',
    ),
    beto('They’ve got a room full of people downstairs who’d love to see how they got their scores. Here.'),
    scene('Beto slides a battered sabotage rig out of his overnight bag. Iara raises an eyebrow.'),
    beto(
      'Here’s the trick. Make the clinic think it’s throwing your records away. All seven go to Archives. You can read them there.',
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
      'On the seventh try, a second medic appears. Iara remembers a uniform and a blank face. Now she sees the name of the person who logged in to play that part. Doctor Célia Vale.',
    ),
    recorded(celia('I’ve got him. You can go.')),
    slip(
      scene('Iara goes. The clinic stamps a green PASS across her back.'),
      'Iara · discharge certificate',
      'Able to decline work. Fit for independent duty. Signed, Dr. Célia Vale.',
    ),
    iara('She came into my test. And all these years I’ve been telling people I walked away.'),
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
