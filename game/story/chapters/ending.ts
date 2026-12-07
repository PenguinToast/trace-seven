import { at, beto, celia, iara, luz, scene, slip, type Line, type StoryContext } from '../script.ts'

export function ending({ eraseTape, clinicTests, betoAnswered, clinicCrew }: StoryContext): Line[] {
  return [
    ...(eraseTape
      ? [
          at(
            'stop',
            'At six, the factory tries to load Célia’s tape. All three copies are gone. When her boss calls, she steps away from the others.',
            'Luz station · bus stop',
            'Week three · Friday · 06:00',
          ),
          celia('I gave her the codes. Yes, I understood what would happen.'),
          scene(
            'Haas cuts her off while she’s looking up the bus home. Sixty years old, out of a job, and she can’t remember the number.',
          ),
          iara('I’ll walk you.'),
          at(
            'clinic',
            'Four months later a storm puts fifty people in the neurology clinic. The twenty new stations never opened. The only neighborhood that had rescue ice was Luz.',
            'Jinteki · neurology clinic',
            'Four months later',
          ),
          scene(
            'Iara visits a man who’s lost most of his words. Pinned over his bed is an old map of the twenty neighborhoods that were promised rescue ice. One of them is his.',
          ),
          iara(
            'Beto, look. He wrote his street number on my arm. He kept pointing at it. I couldn’t tell him when.',
          ),
          beto('You could tell him why.'),
          { ...iara('I did.'), meaning: 'I told him why.' },
          beto('What did he say?'),
          iara('He wanted to know if he could move.'),
          scene('They look up rents near Luz station. They’ve nearly doubled.'),
          at(
            'bench',
            'Half of Célia’s pension goes to her lawyers. She and a crew of volunteers are building a rig so ordinary medics can do the work of rescue ice.',
            'Luz station · workshop',
            'That evening',
          ),
          celia('We got within a tenth of a second of you today.'),
          luz('Too slow.'),
          celia('I know.'),
          scene('Luz sits down at the bench.'),
          luz('Show me.'),
        ]
      : [
          at(
            'bench',
            'Forty glass brains leave the factory over the summer. Célia gets to meet the first woman the morning she wakes up.',
            'Factory · first shift',
            'Over the next three months',
          ),
          celia('I heard her laugh, and I nearly said, good morning, Iara.'),
          iara('What did you say?'),
          celia('Hello.'),
          at(
            'storm',
            'In the next big storm, the new stations intercept eight hundred surges. At one emergency room the staff eat together sitting down, for the first time anyone can remember.',
            'São Paulo',
            'Four months later',
          ),
          slip(
            scene(
              'Two of the new medics quit and keep their pay. A third, Ana, rings Célia from the hills. She’s left to keep bees. She holds the phone out so the doctor can hear them.',
            ),
            'Message from Ana',
            'Tell my partner Rui the hives are up on pallets like he said. You can hear them from my bed.',
          ),
          celia('Ana made me promise to call if anything happened to Rui, her partner.'),
          iara('And will you?'),
          celia('She asked me to.'),
          slip(
            scene(
              'On the roster, Ana’s still at work. Rui’s signing both names so they won’t close the station. He’s lost two days of memory working double shifts. He says, please don’t call her. She’ll come.',
            ),
            'Night roster · in Rui’s handwriting',
            'I can cover till you find someone. Don’t call Ana. She’ll come.',
          ),
          celia('I’ve closed the station. I owe Ana a visit. I promised she’d hear it from me.'),
          iara('I’ll go and sit with him.'),
          celia('Have you got the night off?'),
          { ...iara('I did.'), meaning: 'I had the night off.' },
        ]),
    at(
      'bench',
      clinicCrew
        ? 'In the clinic run by free bioroids, Luz learns to change the seals on her hands. Under the mirror, she hangs a picture of herself thumb-deep in black grease.'
        : 'The fitter who helped move Luz out of the relay comes out of retirement to teach her to change the seals on her hands. They spend whole afternoons watching the monkeys in the factory car park.',
      'São Paulo',
      'Later that year',
    ),
    scene(
      'The radio over the bench carries the president’s promise to veto the bill that would let companies own bioroids. Luz turns it up.',
    ),
    ...(clinicTests
      ? [
          scene(
            'Jinteki sends Luz a progress report. A woman is putting in an earring with a new prosthetic hand. The thumb moves just like hers.',
          ),
          luz(
            'I keep playing it. At the end she turns to somebody you can’t quite see and says, how do I look?',
          ),
        ]
      : [
          scene(
            'Luz turns down an offer to do a second interview. For months she hears her laugh coming out of strangers’ phones. Then, gradually, it stops.',
          ),
          luz('On the train today somebody asked me for directions. I was so happy I took her all the way.'),
        ]),
    scene(
      'At their own station, Iara and Luz write the name of the person who can take them off duty at the top of every shift sheet. The first time Luz writes Célia, she takes the sheet over to her house.',
    ),
    luz('It’s only for tonight, Célia. I’ll ask you again tomorrow.'),
    celia('I’ll be here.'),
    at(
      'radio',
      'A year after the accident, Beto threads his fiftieth bead. Back behind the wheel of ambulance nineteen, he takes the long way home.',
      'Ambulance 19',
      'One year on',
    ),
    ...(betoAnswered
      ? [
          scene(
            'He stops behind a bakery and fills an order for the night crew. Luz always comes out to help him carry it.',
          ),
          beto('I did the plaited ones. Are you proud of me?'),
          luz('Very. That one’s yours. The one that’s coming apart.'),
        ]
      : [
          scene(
            'Iara and Luz argue about who gets the front seat. Once in a while they switch voices on purpose. Beto claims he can always tell.',
          ),
          iara('How?'),
          beto('You’re always the one that asks.'),
        ]),
    at(
      'stop',
      'At the end of the bus line, Iara gets out with two coffees. Célia is waiting on the bench. They’ve started doing this most mornings.',
      'Luz · end of the bus route',
      'One year on · 06:20',
    ),
    celia('Did you get Luz home?'),
    iara('Just now. She was up all night.'),
    celia('Bad one?'),
    iara('A party.'),
    scene(
      'A blue light comes on in a window above the bus stop. A sheet shakes out. For a moment they can see Luz standing on a chair, hanging it over the rod.',
    ),
    celia('Who lives there?'),
    iara('A baker.'),
    celia('Oh, come on. What kind of baker goes to bed at six in the morning?'),
    scene('The window goes dark. Iara holds her cup in both hands.'),
    iara('Somebody else is doing the bread today.'),
  ]
}
