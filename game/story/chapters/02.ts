import { at, beto, iara, luz, scene, unknown, wire, type ChapterWriter } from '../script.ts'

export const aCityInTheDark: ChapterWriter = ({ betoAnswered }) => ({
  side: 'runner',
  deck: 'boosted-runner',
  enemyDeck: 'boosted-corp',
  level: 0,
  mission: 'terms',
  strategy:
    'Conduit rewards Iara for following the calls through R&D. Use its run ability to access an extra card for each virus counter on it.',
  debrief:
    'You can wait between breaches. If Haas adds another layer of ice, take time to find a breaker and build up credits.',
  title: 'A city in the dark',
  time: 'Monday · 06:04',
  location: 'Luz station · rooftop relay',
  recap:
    'A stranger talked Beto through a power surge. She knew Iara’s game of picking a lit window and guessing who lived there. On the recording, even her laugh was Iara’s. They’ve traced the call to the roof of Luz train station.',
  objective: 'Open a private line to Beto’s rescuer.',
  stakes:
    'The voice came from the station’s rescue system. Haas assigns it a new address every few minutes. Take three readings from R&D so Iara can predict the next one.',
  opponent: 'Haas-Bioroid · research lab',
  winLine: iara('I’ve got her on a private line. Listen.'),
  lossLine: iara('I lose her every time the line changes.'),
  opening: [
    at(
      'roof',
      'The address on Beto’s recording leads the two medics to a steel box on the roof of Luz station. They can feel the trains arriving under their feet.',
    ),
    scene('There’s no desk. Nowhere for a medic to sit. The steel box has a silver plate with the name of the company that built it. Haas-Bioroid.'),
    iara('I’ve got the same plate. Left ankle.'),
    beto('Do they make a lot of you?'),
    iara('Bioroids? Millions. Ambulance medics with my particular charm? Very small market.'),
    scene(
      'The box is a relay. Every neural connection in the neighborhood passes through it. Iara finds last night’s accident in the safety log.',
    ),
    beto('That’s new. Rescue ice.'),
    iara('Usually ice keeps people out of a server. Some of it can kill you.'),
    beto(
      'Look. That’s the surge that hit me. Most of it went straight into this box. I got the little bit at the end.',
    ),
    iara(
      'Beto, look at the address next to the voice. It’s the rescue ice. The thing that took the shock for you stayed and talked you through it.',
    ),
    scene(
      'Beto tries to call back. The address has already changed. For security, the lab at Haas gives the ice a new one every few minutes.',
    ),
    iara('There’s a pattern. If I get three different addresses from the lab, I can work out where to call her next.'),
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
    wire(unknown('Each window is somebody plugged into the Net. If it goes red, I take the shock. I watch the whole neighborhood of Luz.')),
    iara('What do we call you?'),
    wire(unknown('Call me that. Luz. When the trains stop here they say it so nicely.')),
    iara('When do you get off?'),
    wire(luz('When the last light goes out.')),
    beto('And does it?'),
    wire(luz('Once I got down to seven.')),
    scene('It’s morning rush hour. A hundred thousand windows come on.'),
    beto('How long have you been on shift?'),
    wire(luz('Nineteen days. When the trains are running it goes quite fast.')),
    iara('Would you like us to get somebody to take over for a while?'),
    wire(luz('Could you get the doctor who made me? I’ve been trying to call her.')),
  ],
  choice: {
    key: 'route',
    prompt: 'Which deck will Iara take to find the doctor?',
    options: [
      {
        value: 'docklands',
        deck: 'docklands',
        label: 'On Foot · Focus on HQ',
        note: 'Look for the number and agenda points in HQ. Telework Contract helps pay for repeat runs.',
        response: iara('I’ll go in through the staff directory. We want a name and a direct line.'),
      },
      {
        value: 'conduit',
        deck: 'conduit',
        label: 'Night Line · Search R&D too',
        note: 'Use Conduit to find agenda points in R&D. You’ll still need to breach HQ for the number.',
        response: iara('I’m bringing Conduit. I’d like to see what else they’re testing.'),
      },
    ],
  },
})
