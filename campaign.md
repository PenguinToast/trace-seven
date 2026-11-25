# Single-player campaign and deckbuilding

Build a complete, locally playable campaign using the supplied game rules, legal cards and artwork. Use the multiplayer rules engine for every match. Write original scenes for this campaign and ground their details in the supplied setting. On a new save, the player can start the first match from the title screen, reach the credits and replay any completed mission.

## Story and learning arc

Give the player a relationship worth playing for. An early ally asks for help with a decision that will affect other people. A recurring opponent has made a conflicting promise to someone else. At the midpoint, let the player take the opponent’s seat and understand what keeping that promise costs. In the finale, a choice from the opening act changes who will trust the player with the outcome. Give each character a name, a specific request and something visible they stand to lose. Choose these details from the setting during writing.

Use the following six playable episodes as a starting structure. Bind every lesson to a legal action and a real card interaction from the supplied content. Put the teaching moment inside the scene that creates the need for it.

| Episode | Scene and consequence | What the player learns and does |
| --- | --- | --- |
| 1. The favor | An ally risks their standing to give the player a first chance. After the match, the player chooses whom to brief. The recipient becomes a contact in episode 3. | Play a short authored position, see the active side’s goal on the board and finish a legal scoring sequence. Offer a scaffolded opening and let the player take over or retry. |
| 2. The second reading | The ally and opponent offer different accounts of the same encounter. The player must commit before getting the whole story. | Play a full starter match with a seeded opening. Read public clues, take an action whose result reveals information, and see why that reveal limits undo. Show one example of a timing preference in context. |
| 3. Terms of help | The contact chosen in episode 1 offers a concrete favor and a condition. Agreeing changes a later conversation. | Choose between two viable reward packages and complete a legal deck edit. Each package should change a recognizable play pattern. Play an encounter where either choice works. |
| 4. Across the table | Switch seats for a chapter. The former opponent has promised someone a result by the end of the match. Show the same event from their side, including one detail the player could not have learned in episode 2. | Pilot a starter deck for the other side. Learn its distinct objective, which information it can see and what the first side can infer. Keep its collection and deck edits separate. |
| 5. The cost | One of the two people the player helped now asks them to break an earlier promise. Make the choice change the upcoming opponent or encounter. | Scout a public opponent profile, tune a previously built deck and compare the change with the saved version. Let the player retain an earlier build if it already supports their plan. |
| 6. The reckoning | Return to the opening location. Give both principals a scene before the last match. Resolve the promise, show the cost of the outcome and close with a playable rematch. | Win a full match with ordinary rules and the player’s legal deck. Offer optional hints. In the epilogue, show how two named choices changed people’s lives, plus a short record of a decisive public play. |

Write the actual opening exchange, decision text, response, pre-match and post-match scenes, and ending variants for each route. Keep scenes skippable and available in a journal. Returning after a loss should reveal a specific observation about the last match. Give immediate access to retry, practice and the deck editor. A story decision that changes the opponent should have a visible consequence even when both paths later reach the same mission.

### An original story for the supplied workshop cards

Give the campaign a concrete object both sides need. Lio's repair shop has the last intact length of sailcloth from the town ferry *Ada*. Ferry crew chief Oda wants it cut into working patches before the winter crossing. Lio promised the families of the nine people lost on the ferry that their relatives' stitched initials would survive in one piece. Oda stitched one of those initials herself. The two workshops present samples to the town before anyone cuts the cloth. In the opening, Oda turns the cloth over, touches the rough side, and says, “My sister put her knot on the wrong side. Every winter I felt it through my glove.”

In episode 1 the player chooses who gets to inspect the original first, Oda or the families' keeper Jan. In episode 2 each workshop submits a concealed sample. Let the private inspection teach the difference between what the player knows and what they can honestly claim the other workshop knew. In episode 3 Oda offers spare material and a quick, reliable scoring line. Jan offers a fold that preserves the old stitch and pays off a beat later. Preview the swapped cards and play out the difference in the next match.

In episode 4 the player takes Oda's seat. Her crew has enough sound cloth for one crossing, and a passenger already sold their bed to pay the fare. In episode 5 the first contact asks the player to open their sample to public inspection. Agreeing brings the keeper to the review. Declining gives the crew a private trial before the review. In episode 6 the winning design determines the fate of the cloth. The earlier disclosure determines who stands beside Lio when he asks for the scissors or hangs the memorial. Show either a working patch whose reverse still holds a sister's knot or an intact memorial hanging over an empty ferry slip. Carry the decision into the journal and let a rematch explore another design.

## From a card reward to a deck the player understands

- Ship legal starter lists with exact card IDs, quantities and side, plus a one-sentence plan and an example opening decision. Show each card’s complete rules text and accessible artwork description in the editor.
- Author each reward as a bundle the player can actually use. Explain the role of the incoming cards, suggest equal-sized cuts when required, and preview the before and after lists, card counts and legal status. Accepting a suggestion is optional. A reversible reward preview lets players inspect both paths before choosing one.
- Allow adding, removing, filtering and searching cards, inspecting a saved list, duplicating it and testing it in a practice match. Use the same versioned deck validator as multiplayer and display each violation beside the affected cards. Keep the last legal deck playable while the player experiments with an unfinished draft.
- Teach a concrete trade. For example, ask the player to identify which card in a starter list helps their opening and which payoff they can afford to see less often. Display the actual game-relevant properties that change when they make the swap. Write the suggested cuts after playing both builds.

## Mission content and opponent behavior

Store missions as versioned data. A mission specifies its stable ID, prerequisites, playable side, scene graph, choice effects, legal deck pools, opponent policy, opening setup, lesson triggers, completion condition and reward grant ID. Reference cards by stable catalog ID. Provide a mission loader and content validation that find missing assets, broken scene edges, unbound lesson triggers, illegal starter or opponent decks, and reward paths that leave a required mission unplayable.

Use the normal match entry point for ordinary matches. For an authored puzzle, supply a deterministic seed and a valid setup fixture that the engine can load and verify. When a scene calls for a particular opening, preserve that fixture across retries. Distinguish practice attempts from story progress.

The opponent receives its own seat view, public events, its existing observations, and legal choices the rules permit it to make. Base its evaluations on likely outcomes from that information. If it explores hypothetical draws or concealed cards, draw samples from what that seat could believe. Give opponents recognizable plans and expose public tendencies in pre-match scouting. A tutorial can script an opponent’s opening choices within the legal action list. Handle unexpected player choices with a fallback policy that finishes the match.

Contextual hints should state the player’s current goal, point to available actions, then explain one recommendation on request. Offer each level separately. An explanation can use only information the player’s seat already knows. Keyboard and touch users must be able to trigger, dismiss and revisit every hint.

## Saving and resuming

Persist the active match checkpoint, replay branch, content version, journal flags, completed missions, earned card quantities, saved decks and pending reward selection. Commit mission completion and its reward atomically using a stable grant ID. Retrying, rematching, closing during a reward screen or loading a completed save must preserve the player’s collection correctly. Resume at the pending legal decision after a mid-match restart. A player using permitted undo in an active match should see hints and objectives recalculate from the active branch.

## Campaign acceptance

1. Play from a fresh save through the finale on both opening story routes. Confirm the contact reappears, the later branch changes an encounter, both sides are playable, the epilogues name relevant choices and the journal survives restart.
2. Win episode 3 using each proposed reward package. Submit an illegal edit, read the actionable validator error, and start a practice match with the previous legal list. Verify that returning from practice preserves the story checkpoint.
3. Close during a match prompt, after a win and during reward selection. Resume each time. Complete a rematch and verify that the reward was granted exactly once.
4. Construct two positions with identical opponent observations but different concealed player cards. With the same policy seed and legal choices, the AI must choose identically. Check hints and post-match observations for leaks while any information remains concealed.
5. Complete the first episode and deck edit with only the keyboard, then on a narrow touch screen. Inspect a card, dismiss a hint, revise a cut, confirm the deck, play the next match and return to the journal on each device.
