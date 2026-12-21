# Second Shift voices

The campaign uses the quiet [GPT-Realtime-2.1](https://developers.openai.com/api/docs/models/gpt-realtime-2.1) cast. All speech is AI-generated. The game plays prerecorded 24 kHz, mono, 128 kbps MP3s. Local builds use the files in `public/voice`. Public builds load the versioned media. Players need no API key. Listen to the [revised opening](../design/second-shift-quiet-opening.mp3). Auto keeps the pauses from the [quiet audition](../design/second-shift-realtime-quiet.mp3) for the retained lines and stops at the end of each scene.

Sage narrates in a dry, conversational register. Cedar plays Beto. Iara, Luz and Célia share Marin because the resemblance of their voices matters to the story. Individual directions vary how they pace a sentence, where they hesitate and what they let the listener hear. Calls and archived recordings use a narrower frequency range. The narrator sits slightly below the dialogue in the mix.

Edition `second-shift.4` uses 473 distinct performances. Each scene carries the important information in speech. A line’s optional `readout` shows the actual document. Auto counts the time spent speaking toward the time needed to read it. The journal preserves both the document and the voice.

## Check coverage

From the game directory, run this command.

```sh
node --experimental-strip-types story/voiceScript.ts --check
```

The [script](recordedLines.ts) walks chapters, choices, match outcomes and flatline variants. The check catches key collisions and missing or empty clips. Omit `--check` to print the cue list as JSON. The `r1-` key hashes the speaker, text and channel so identical cues share one clip. The [media manifest](../deploy/media-paths.mjs) includes those keys and `silence.mp3`. Counting files in `public/voice` also picks up retired takes.

## Record a script change

Recording new audio sends the selected text and acting directions to OpenAI's public Realtime API and incurs charges. Get approval for the script and budget and check current rates first. Use Node 22.13+, Python with `websockets>=15` and `numpy`, and FFmpeg with libmp3lame. Supply `OPENAI_API_KEY` to the recorder only. Keep the work directory private and outside the served game.

1. The recorder and mastering script read the cue list directly. The recorder also reads all `direction-*.json` files in this folder. Give every new character cue an acting direction keyed by its eight-digit hexadecimal hash. See the [fourth edition’s directions](direction-4.json). The narrator has a common direction in [recordRealtime.py](recordRealtime.py). An individual note can clarify a pronunciation.
2. Set `work` to a persistent working directory and `budget` to the approved cumulative USD limit. Use the same directory and limit for retries and retakes.
3. Record, master and check the assets.

```sh
umask 077
python story/recordRealtime.py "$work" --budget "$budget"
python story/masterRealtime.py "$work"
node --experimental-strip-types story/voiceScript.ts --check
```

Existing takes are skipped. Use `--retake HASH` on the recorder for a replacement and optionally `--clarity` to slow the delivery. Generation is nondeterministic. Preserve the originals before a retake. The working directory contains PCM and a usage ledger with returned transcripts. Each request reserves a conservative allowance and settles at the undiscounted token rates in the recorder. Unsettled reservations count against the limit. This is a local safeguard using estimated prices. It cannot determine the actual account bill.

[masterRealtime.py](masterRealtime.py) works offline and re-encodes new or changed PCM. Compare recordings with the script by ear before release, particularly names and short lines. A matching provider transcript alone cannot guarantee clear speech. Rebuild after replacing a take. The script key stays the same when only the audio changes, but the build gives the changed MP3 a new URL.

Listen through the pause after each line. In 48 narrator takes, a faint tick followed the last word. We lowered the gain in the final MP3 frames without re-encoding the speech or changing the clip lengths. Remastering from the original PCM can undo that cleanup. To screen a new master, flag peaks of at least −50 dBFS in the last 50 ms that exceed the peak 200–60 ms before the end by more than 10 dB. Check each by ear before fading the quiet tail. Preserve final consonants and breaths.
