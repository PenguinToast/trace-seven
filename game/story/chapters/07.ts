import { at, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const aPricePerPair: ChapterWriter = ({ runnerDeck, flatline }) => ({
  side: 'corp',
  deck: 'blackout',
  enemyDeck: runnerDeck,
  level: 1,
  mission: 'fraud',
  strategy:
    'Célia now controls the ice Iara faced. Rez Ping during a run on its server to give Iara a tag before she can break its subroutine. Freedom of Information needs one fewer advancement counter for each tag she still has.',
  debrief:
    'Iara can clear her tags, but you keep your progress. If she avoids your servers, use the time to score.',
  title: 'A price per pair',
  time: 'Thursday · 11:30',
  location: 'Haas-Bioroid · factory boardroom',
  recap:
    'On her seventh try Iara left a patient with Célia. The clinic counted a handover as a refusal. Célia thinks a partner on every shift could give the next generation a way to leave. Iara has other plans.',
  objective: 'Save the recording Haas uses to make rescuers.',
  stakes:
    'This time you’re defending Haas against Iara. Tag her to locate her rig and score an agenda to lock down the master tape. A flatline will stop her, but it could injure her.',
  opponent: 'Iara',
  opponentPortrait: 'Iara',
  winLine: flatline
    ? celia('Iara? I can’t get a signal from your rig. Please pick up.')
    : celia('I’ve got your rig, Iara. Get out. Now.'),
  lossLine: celia('You’ve done it. What do you propose I tell the city?'),
  opening: [
    at(
      'desk',
      'Thursday morning at Haas. The order calls for two hundred and forty glass brains. One sealed into every new relay, the way Luz was. The company still lists them as equipment. Doctor Vale gets to her feet.',
    ),
    celia(
      'I need to build them in pairs. Someone to take over at every station. Two salaries. Two bodies that belong to them, so they can leave.',
    ),
    slip(
      scene(
        'Finance sends back a map. With wages and bodies, the city can afford forty medics. Twenty stations get a pair. Two hundred and twenty get nothing.',
      ),
      'City bids · same budget',
      '240 stations with a single brain wired in, or 20 with two paid medics each.',
    ),
    celia('Then put in for twenty. Show me who’s on the waiting list.'),
    scene(
      'On the waiting list is the street where Célia’s son lives. She’s still looking at it when Iara calls.',
    ),
    wire(iara('You still have time to stop the order.')),
    celia('I’ve got a way to get them off shift. I can give them pretty good lives.'),
    wire(
      iara(
        'You remember the man on the kitchen floor? Sometimes the spoon in Beto’s cup makes that noise. I have to open my hand one finger at a time.',
      ),
    ),
    celia('I’m sorry.'),
    wire(iara('I’ve had my directives changed twice. First bad call and I’m a week old again.')),
    celia(
      'We’ve tried building rigs that any willing medic could use. By the time the medic feels a surge, it’s already hit the patient.',
    ),
    wire(iara('You’re placing an order for people who’ll feel like that till the day they die.')),
    scene('An intrusion alarm sounds in the vault. Célia recognizes the rig.'),
    celia('You’re coming for my brain-tape.'),
    wire(
      iara(
        'I know what I’m erasing, Célia. A pattern on a factory server. Luz keeps every minute of her life. So do I. Nobody else wakes up like us.',
      ),
    ),
    celia('Have you told her what you’re doing?'),
    wire(iara('I’ll tell her when it’s done.')),
    celia('Iara, get away from the tape. I will put a trace on you.'),
  ],
  closing: [
    slip(
      at(
        'bench',
        'The master tape is safe. Célia calls off security and goes to find Iara at the workshop at Luz station.',
        'Luz station · workshop',
        'Thursday · 14:15',
      ),
      'Célia to the factory floor',
      'Reserve the floor space. Nobody cuts glass until we’ve tried this at Luz.',
    ),
    ...(flatline
      ? [
          scene(
            'A fuse in Iara’s neck blew before the surge reached the glass. She’s fishing the pieces out with tweezers.',
          ),
          celia('Let me look at that.'),
          iara('I’ll let you look at that when you can look me in the eye.'),
        ]
      : [iara('I’ve put the rig down.'), celia('I know. I’ve been watching you.')]),
    celia(
      'Iara, the board gave me two weeks to try out a pair at one station. After that they can go back to the original order. I need to know the one going home can actually go.',
    ),
    wire(luz('If you two are finished, I’d like to ask something.')),
    wire(
      luz(
        'Iara. Say you’d got there a month ago. Before they made me. Would you still have erased it?',
      ),
    ),
    iara('I don’t know.'),
    wire(
      luz(
        'I like being alive. I get quite frightened when you talk about making sure nobody has to be me.',
      ),
    ),
    iara('I should have asked you. I knew what you’d say.'),
    wire(
      luz(
        'And you, Doctor. When you stand up at a meeting and say I can leave, where is it you see me going?',
      ),
    ),
    scene('Luz lights up the handle on the box.'),
    wire(luz('I’ve been somebody’s luggage for three days.')),
    celia('I can get you a body with arms and legs. Haas would pay.'),
    wire(
      luz(
        'I want the bill in my name. I’ve got two offers. Jinteki will pay if I test their hands for a year. NBN wants five minutes of me, live, on every screen in town.',
      ),
    ),
    wire(luz('I need you to look at the small print with me.')),
  ],
  choice: {
    key: 'body',
    prompt: 'How does Luz want to pay for a body of her own?',
    options: [
      {
        value: 'clinic',
        label: 'A year of tests at Jinteki',
        note: 'Every Wednesday the lab will study her hands to improve its prosthetics. She gets to keep her face off the news.',
        response: wire(
          luz('All right. I’ll give Jinteki my Wednesdays. I want the first morning to myself.'),
        ),
      },
      {
        value: 'studio',
        label: 'Five minutes live on NBN',
        note: 'One appearance and the debt’s paid. Anyone with a screen will know what she looks and sounds like.',
        response: wire(
          luz(
            'I’ll give them five minutes. They want me to save somebody on camera. I’ve got something else in mind.',
          ),
        ),
      },
    ],
  },
})
