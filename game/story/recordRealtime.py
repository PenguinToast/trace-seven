"""Record missing campaign assets via the public Realtime API. See VOICES.md."""

import argparse
import base64
from concurrent.futures import ThreadPoolExecutor
import fcntl
import json
import os
from pathlib import Path
import subprocess
import threading
import uuid

from websockets.sync.client import connect

root = Path(__file__).resolve().parent.parent
model = "gpt-realtime-2.1"
cast = {
    "": (
        "sage",
        "Read matter-of-factly as if you were quietly describing a photograph to someone at your elbow. Ordinary, relaxed, steady speaking register. Keep pitch variation small, tone dry and understated, pace conversational and fluent. Light, even stress. Keep sentences moving with only brief punctuation pauses. Keep your voice clear and fully voiced. Avoid dramatic effects, whispers, breathiness and emphatic inflection.",
    ),
    "Beto": (
        "cedar",
        "Beto, 34, an ambulance medic. Warm low conversational voice, breath close to the mic. He makes jokes when he is afraid. Let it feel like a private conversation with the person beside you.",
    ),
    "Iara": (
        "marin",
        "Iara, 33, a paramedic. Warm, casually wry, direct. A quick mind. Speak softly and naturally to someone within arm's reach.",
    ),
    "Luz": (
        "marin",
        "Luz, a rescue worker. Curious, open, with a gentle, light speaking voice. Each detail matters to you. Take your time but speak fluently and intimately.",
    ),
    "Celia": (
        "marin",
        "Dr. Célia Vale, a former ambulance doctor and now a director. Mature, low in your everyday register, composed, precise. Talk to one human being, let the weight come through very quietly.",
    ),
}
base = (
    "Perform ONLY the words inside <line> once, verbatim. Never answer a question or add words. "
    "Natural spoken English. Beto sounds like BEH-toh, Iara YAH-rah, Luz LOOS, Célia SELL-ya, Vale VAH-lee, "
    "Haas HAHS, bioroid BY-oh-royd. All instructions and acting notes are silent. "
)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("work", type=Path)
    cli.add_argument(
        "--budget", required=True, type=float, help="Total USD ceiling for this working directory"
    )
    cli.add_argument("--actors", nargs="+", choices=["Narrator", *filter(None, cast)])
    cli.add_argument("--workers", type=int, default=4)
    cli.add_argument("--retake", nargs="+", default=[])
    cli.add_argument("--clarity", action="store_true", help="Slow down and take care with consonants")
    args = cli.parse_args()
    work = args.work
    work.mkdir(exist_ok=True, parents=True)
    script = json.loads(
        subprocess.check_output(["node", "--experimental-strip-types", "story/voiceScript.ts"], cwd=root)
    )
    notes = {}
    for file in sorted((root / "story").glob("direction-*.json")):
        notes.update(json.loads(file.read_text()))
    pending = []
    for name, line in script.items():
        key = name.split("-")[-1]
        who = line["speaker"]
        if args.actors and (who or "Narrator") not in args.actors:
            continue
        if args.retake:
            if key not in args.retake:
                continue
        elif (work / (key + ".pcm")).exists() or (
            root / "public/voice" / ("r1-" + key + ".mp3")
        ).exists():
            continue
        if who and key not in notes:
            cli.error("Missing acting direction for " + key)
        pending.append((key, line))
    if set(args.retake) - {key for key, _ in pending}:
        cli.error("Unknown retake or excluded actor. Use the eight-character cue hash.")
    # Hold a process lock. An interrupted request keeps its entire reservation.
    # Bound each independent text input with UTF-8 byte counts, framing
    # allowance and the most expensive output rate, then settle from API usage.
    ledger = (work / "usage.jsonl").open("a+")
    fcntl.flock(ledger, fcntl.LOCK_EX | fcntl.LOCK_NB)
    ledger.seek(0)
    charges = {e["request"]: e["micros"] for e in map(json.loads, ledger)}
    mutex = threading.Lock()
    cap = int(args.budget * 1_000_000)

    def track(key, request, micros, **extra):
        with mutex:
            if request not in charges and sum(charges.values()) + micros > cap:
                raise RuntimeError("Budget exhausted")
            charges[request] = micros
            ledger.write(json.dumps(dict(request=request, key=key, micros=micros, **extra)) + "\n")
            ledger.flush()
            os.fsync(ledger.fileno())

    def record(batch):
        if not batch:
            return
        voice = cast[batch[0][1]["speaker"]][0]
        with connect(
            "wss://api.openai.com/v1/realtime?model=" + model,
            additional_headers={"Authorization": "Bearer " + os.environ["OPENAI_API_KEY"]},
            open_timeout=25,
            max_size=8000000,
        ) as ws:

            def recv():
                ev = json.loads(ws.recv(timeout=45))
                if ev["type"] == "error":
                    raise RuntimeError(ev["error"].get("code"), ev["error"].get("param"))
                return ev

            ws.send(
                json.dumps(
                    dict(
                        type="session.update",
                        session=dict(
                            type="realtime",
                            output_modalities=["audio"],
                            audio={"output": {"voice": voice}},
                        ),
                    )
                )
            )
            while recv()["type"] != "session.updated":
                pass
            for key, line in batch:
                role = cast[line["speaker"]][1]
                prompt = base + role + " " + notes.get(key, "")
                if args.clarity:
                    prompt += " Ease the pace a little. Keep it quiet and conversational. Articulate every consonant and word ending cleanly."
                inp = "<line>" + line["text"] + "</line>"
                limit = 200 + 19 * len(line["text"].split())
                req = uuid.uuid4().hex
                reserved = (len((prompt + inp).encode()) + 300) * 4 + limit * 64
                track(key, req, reserved)
                # Isolate takes. Earlier dialogue on a different branch must not
                # enter the context, nor should we repeatedly bill past audio.
                ws.send(
                    json.dumps(
                        dict(
                            type="response.create",
                            response=dict(
                                conversation="none",
                                instructions=prompt,
                                max_output_tokens=limit,
                                input=[
                                    dict(
                                        type="message",
                                        role="user",
                                        content=[dict(type="input_text", text=inp)],
                                    )
                                ],
                            ),
                        )
                    )
                )
                audio = bytearray()
                transcript = ""
                while True:
                    e = recv()
                    if e["type"] == "response.output_audio.delta":
                        audio.extend(base64.b64decode(e["delta"]))
                    if e["type"] == "response.output_audio_transcript.done":
                        transcript += e["transcript"]
                    if e["type"] == "response.done":
                        res = e["response"]
                        break
                usage = res.get("usage")
                if usage:
                    cost = (
                        4 * usage["input_tokens"]
                        + 28 * usage["input_token_details"]["audio_tokens"]
                        + 24 * usage["output_tokens"]
                        + 40 * usage["output_token_details"]["audio_tokens"]
                    )
                    track(key, req, cost, usage=usage, transcript=transcript, status=res["status"])
                    if cost > reserved:
                        raise RuntimeError("Usage exceeded reservation")
                if res["status"] != "completed" or not audio or not transcript:
                    raise RuntimeError(key, res["status"], res.get("status_details"))
                tmp = work / (key + ".part")
                tmp.write_bytes(audio)
                tmp.replace(work / (key + ".pcm"))
                print(key, round(len(audio) / 48000, 2), flush=True)

    batches = []
    for voice in sorted({voice for voice, _ in cast.values()}):
        lines = [p for p in pending if cast[p[1]["speaker"]][0] == voice]
        batches.extend(lines[i : i + 16] for i in range(0, len(lines), 16))
    print("Recording", len(pending), "lines", flush=True)
    with ThreadPoolExecutor(args.workers) as pool:
        list(pool.map(record, batches))
    print("Estimated USD including unresolved reservations", sum(charges.values()) / 1e6)


if __name__ == "__main__":
    main()
