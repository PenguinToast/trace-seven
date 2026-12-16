import { at, beto, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const aPrivateNumber: ChapterWriter = ({ betoAnswered, runnerDeck }) => ({
  side: 'runner',
  deck: runnerDeck,
  enemyDeck: 'blackout',
  level: 1,
  mission: 'license',
  strategy:
    runnerDeck === 'conduit'
      ? 'Conduit can help you find agendas in R&D. When you go to HQ for the number, budget a click and 2 credits per tag to shake NBN off your trail.'
      : 'Docklands Pass gives you another chance to find an agenda on your first HQ breach each turn. Budget a click and 2 credits per tag to shake NBN off your trail.',
  debrief:
    'Breaking Ping’s subroutine won’t prevent the tag it gives when rezzed during your run. While you’re tagged, B-1001 can stop runs on other servers and End of the Line can deal 4 meat damage.',
  title: 'A private number',
  time: 'Monday · 07:10',
  location: 'Luz station · rooftop relay',
  recap:
    'Beto’s rescuer named herself Luz after the station where she works. She’s been on duty for nineteen days straight. She wants to speak to the doctor who made her.',
  objective: 'Get the doctor’s private number.',
  stakes:
    'Only the doctor who built Luz can stop the reset. Stolen agendas give Iara clearance to read the number in HQ. Clear any tags before NBN follows her trail back to Luz.',
  opponent: 'NBN · network security',
  winLine: iara('I’ve got the doctor. Luz, stay with me.'),
  lossLine: iara('NBN has the line. Luz, don’t say another word.'),
  opening: [
    at(
      'roof',
      'Luz wants the doctor who built her. Looking for a name, Iara opens a hatch on the side of the relay. Inside, a little arm is polishing a long piece of glass.',
    ),
    iara('Beto. Look in here.'),
    beto('Is that what I think it is?'),
    iara(
      'You’ve seen mine on a scan. Same size, down to the little notch where I plug in. She’s got a bioroid brain.',
    ),
    beto('Then she’s free. You can’t own a bioroid in Brazil.'),
    iara('Look what they’ve put her down as. Network equipment.'),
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
              'Beto, you left a message for your mother in case you died. If Dispatch opens that file, they’ll hear it too.',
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
      'Haas pays another company, NBN, to guard its staff directory. If they trace Iara to the roof, the reset crew will get to Luz before the doctor does.',
    ),
  ],
  closing: [
    at(
      'desk',
      'The doctor appears on Iara’s screen, spoon halfway to her mouth. She looks about sixty. Her badge reads Célia Vale, Director of Rescue Systems.',
    ),
    wire(celia('What happened?')),
    iara('My name’s Iara. I’m at Luz train station. Your rescue system wants to speak to you.'),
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
    iara('So Luz and I both started out as a recording of you. Did you play the window game, too?'),
    wire(celia('Every night on the ambulance. My boy used to ask me who I’d seen.')),
    scene('For the first time in her life Iara sees what her own face might look like when it’s old.'),
    wire(celia('Iara?')),
    iara('Doctor, listen to me. The station’s about to erase everything Luz remembers. I need you to stop it.'),
  ],
})
