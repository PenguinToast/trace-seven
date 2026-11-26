import { at, beto, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const aPrivateNumber: ChapterWriter = ({ betoAnswered, runnerDeck }) => ({
  side: 'runner',
  deck: runnerDeck,
  enemyDeck: 'blackout',
  level: 1,
  mission: 'license',
  strategy:
    runnerDeck === 'conduit'
      ? 'Conduit can find the points you need in R&D. When you go to HQ for the number, budget a click and 2 credits per tag to shake NBN off your trail.'
      : 'Docklands Pass gives you another chance to find an agenda on your first HQ breach each turn. Budget a click and 2 credits per tag to shake NBN off your trail.',
  debrief:
    'Breaking Ping won’t prevent the tag it gives when rezzed. While you’re tagged, B-1001 can stop runs on other servers and End of the Line can deal 4 damage.',
  title: 'A private number',
  time: 'Monday · 07:10',
  location: 'Luz · exchange roof',
  recap:
    'Beto’s rescuer named herself Luz after the station where she works. She’s been on duty for nineteen days straight. She wants to speak to the doctor who made her.',
  objective: 'Get the doctor’s private number.',
  stakes:
    'The station counts Luz’s calls for help as faults. Soon it will wipe her memory. Iara needs clearance to read the company directory in HQ and a way out that NBN can’t trace.',
  opponent: 'NBN · network security',
  winLine: iara('I’ve got the doctor. Luz, stay with me.'),
  lossLine: iara('NBN has the line. Luz, don’t say another word.'),
  opening: [
    at(
      'roof',
      'Iara kneels on the hot gravel and opens an inspection hatch. Inside, a tiny arm is polishing a long piece of glass.',
    ),
    iara('Beto. Look in here.'),
    beto('Is that what I think it is?'),
    iara(
      'You’ve seen mine on a scan. Same size, down to the little notch where I plug in. She’s got a bioroid brain.',
    ),
    beto('Then she’s free. You can’t own a bioroid in Brazil.'),
    iara('You ever see a security system get a lunch break? Who would you even ask?'),
    wire(luz('When I try to call out, they send the arms in to clean me.')),
    slip(
      scene(
        'Every time Luz tries to call the doctor, the station logs a fault. Iara checks the service panel. A factory reset is already queued. It’ll wipe everything Luz remembers.',
      ),
      'Maintenance log',
      '19 attempts to reach Rescue Systems. Factory reset queued.',
    ),
    iara('Luz, why that doctor?'),
    wire(luz('Her voice is the first one I remember. She asked me if I could see the lights.')),
    ...(betoAnswered
      ? [
          beto('We could call from the ambulance.'),
          wire(
            luz(
              'They’ll want to play your call back. The part before the bakery. Would you be all right with that?',
            ),
          ),
          beto('I’d rather they didn’t.'),
        ]
      : [
          wire(luz('Does she come to see you sometimes, Iara?')),
          iara('The doctor? I don’t know who made me. I’ve never asked.'),
        ]),
    iara('We’ll leave Dispatch out of it. I’ll get the doctor on her private line.'),
    scene(
      'The media giant NBN also runs security on the company directory. A tag on Iara could lead security straight back to the open hatch.',
    ),
  ],
  closing: [
    at(
      'desk',
      'The doctor appears on Iara’s screen, spoon halfway to her mouth. She looks about sixty. Her badge reads Célia Vale, Director of Rescue Systems.',
    ),
    wire(celia('What happened?')),
    iara('We’re at the exchange in Luz. The ice asked to speak to you.'),
    wire(
      celia(
        'You’re going to hear a voice when it gets to work. Some of the responses are quite elaborate.',
      ),
    ),
    wire(
      luz(
        'Doctor, when I’m very tired, sometimes I see just one window. There’s a boy shaking a sheet out of it.',
      ),
    ),
    scene('The doctor lowers the spoon.'),
    wire(luz('What should I do when there’s only one?')),
    wire(celia('Nothing. You can stop now.')),
    wire(luz('I don’t know how.')),
    iara('You sound like us, Doctor.'),
    wire(
      celia(
        'Iara, I was thirty-two when I let Haas record my brain. We call that recording a tape. It’s the pattern we used to make the ice.',
      ),
    ),
    iara('And ambulance medics?'),
    wire(celia('Just one, eight years ago. You, Iara.')),
    scene('For the first time in her life Iara sees what her own face might look like when it’s old.'),
    wire(celia('Iara?')),
    iara('You’ve got another one now. Here’s what your people are about to do to her.'),
  ],
})
