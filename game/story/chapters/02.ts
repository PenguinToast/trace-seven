import { at, beto, iara, luz, scene, unknown, wire, type ChapterWriter } from '../script.ts'

export const aCityInTheDark: ChapterWriter = ({ betoAnswered }) => ({
  side: 'runner',
  deck: 'boosted-runner',
  enemyDeck: 'boosted-corp',
  level: 0,
  mission: 'terms',
  lesson:
    'R&D holds the Corp’s deck. Breach it on separate turns. Install Conduit and add a virus counter after each successful R&D run. Use Conduit’s own run ability to access an extra card per counter.',
  debrief:
    'Match the ice. Unity breaks code gates, Cleaver breaks barriers and Carmen breaks sentries. After a breach, spend spare clicks on money or cards for the next turn.',
  title: 'A city in the dark',
  time: 'Monday · 06:04',
  location: 'Luz · exchange roof',
  recap:
    'A stranger talked Beto through a power surge. She knew Iara’s game of picking a lit window and guessing who lived there. On the recording, even her laugh was Iara’s. They’ve traced the call to the district of Luz.',
  objective: 'Open a private line to Beto’s rescuer.',
  stakes:
    'The voice belongs to the rescue ice, a defense that took the shock for Beto. Iara has to follow it from call to call through the company’s research server.',
  opponent: 'Haas-Bioroid · field trials',
  winLine: iara('I’ve got her on a private line. Listen.'),
  lossLine: iara('I lose her every time the line changes.'),
  opening: [
    at(
      'roof',
      'Trains roll into Luz station below them. The calls go through a steel box on the station roof. There’s barely room for the two medics to stand around it.',
    ),
    scene('Beto sits on a cooling fan. Between his knees, a silver badge gleams. Haas-Bioroid.'),
    iara('I’ve got the same plate. Left ankle.'),
    beto('Do they make a lot of you?'),
    iara('Bioroids? Millions. Ambulance medics with my particular charm? Very small market.'),
    scene(
      'She brings the station up on her rig. Thousands of people in the neighborhood use it to plug their minds into the Net.',
    ),
    beto('That’s new. Rescue ice.'),
    iara('Usually ice keeps people out of a server. Some of it can kill you.'),
    beto(
      'This kind felt my rig burning me. Put itself between me and the current. Fast enough I still get to use my legs.',
    ),
    iara(
      'Beto, there’s nobody else on your call. The ice stayed on with you. That’s who you made the bread with.',
    ),
    scene(
      'A research server is testing the ice on live traffic. Iara watches it jump from one connection to the next.',
    ),
    iara('If I follow it through three calls, I can set up a private line.'),
  ],
  closing: [
    at(
      'windows',
      'The signal clears. Inside her rig, Iara sees a city with no streets. Just windows, lit from within.',
    ),
    ...(betoAnswered
      ? [
          beto('Hello. It’s the baker’s boy.'),
          wire(unknown('Can you feel your feet?')),
          beto('Yes. We’re on the roof right over you. Feel that?'),
          scene('He stamps twice. Two of the windows blink.'),
          wire(
            unknown(
              'I wanted to tell you about the oven. You sang right through the timer. We burned the last lot.',
            ),
          ),
          beto('We always did. I want you to meet Iara.'),
        ]
      : [
          iara('My name is Iara. Beto’s with me. He walked all the way here.'),
          wire(unknown('Please say something else.')),
          iara('Who taught you to play the window game?'),
          wire(unknown('I thought that was me speaking.')),
          iara('I know. I keep listening for the difference.'),
          wire(unknown('I’ve never had to wait to hear what I was going to say.')),
        ]),
    scene(
      'The voice fills Iara’s headset. It’s like hearing herself on a recording, except that this woman sounds tired.',
    ),
    wire(unknown('Look up. The windows are people using the Net. I’ve got all of Luz tonight.')),
    iara('What do we call you?'),
    wire(unknown('Call me that. Luz. When the trains stop here they say it so nicely.')),
    iara('When do you get off?'),
    wire(luz('When the last light goes out.')),
    scene('It’s morning rush hour. A hundred thousand windows come on.'),
    beto('How long have you been on shift?'),
    wire(luz('Nineteen days. When the trains are running it goes quite fast.')),
    iara('Would you like us to get somebody to take over for a while?'),
    wire(luz('Could you get the doctor who made me? I’ve been trying to call her.')),
  ],
  choice: {
    key: 'route',
    prompt: 'How will Iara look for the doctor?',
    options: [
      {
        value: 'docklands',
        deck: 'docklands',
        label: 'Go straight to the staff directory',
        note: 'Take On Foot. Telework Contract pays for repeated runs on HQ, where the doctor’s number is listed.',
        response: iara('I’ll go in through the staff directory. We want a name and a direct line.'),
      },
      {
        value: 'conduit',
        deck: 'conduit',
        label: 'Search the research lab too',
        note: 'Take Night Line. Trade some income for Conduit to dig through R&D. The number is still in HQ.',
        response: iara('I’m bringing Conduit. I’d like to see what else they’re testing.'),
      },
    ],
  },
})
