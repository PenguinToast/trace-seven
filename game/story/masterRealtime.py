"""Master locally recorded 24 kHz mono s16le cues. Requires NumPy, Node and FFmpeg."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

import numpy as np

root = Path(__file__).resolve().parent.parent
destination = root / 'public/voice'
rate = 24000


def pace(x, narrator):
    # Ignore slow drift removed by the high-pass filter. Measure peaks so
    # even a quiet breath or consonant interrupts a gap. Edit the original.
    total = np.cumsum(np.pad(x, (96, 96), mode='edge'))
    audible = np.abs(x - (total[192:] - total[:-192]) / 192)
    begin, end = np.flatnonzero(audible > .0025)[[0, -1]]
    clip = slice(max(0, begin - 1920), end + 2880)
    x, audible = x[clip], audible[clip]
    block = 240
    peak = audible[:len(x) // block * block].reshape(-1, block).max(axis=1)
    edges = np.flatnonzero(np.diff(np.r_[False, peak < .0025, False]))
    floor = 36 if narrator else 54  # 10 ms blocks
    blend = np.linspace(0, 1, block)
    for start, end in reversed(edges.reshape(-1, 2)):
        if start == 0 or end == len(peak) or end - start <= floor:
            continue
        keep = floor + min(14, (end - start - floor) // 4)
        a = (start + keep // 2) * block
        b = a + (end - start - keep) * block
        splice = (1 - blend) * x[a:a + block] + blend * x[b:b + block]
        x = np.concatenate((x[:a], splice, x[b + block:]))
    return x


def master(data, cue, path):
    x = np.frombuffer(data, dtype='<i2').astype(np.float64) / 32768
    active = x[np.abs(x) > .005]
    if len(active) < 240 or len(x) < rate // 10:
        raise ValueError(f'Silent or incomplete cue: {path.name}')
    who = cue['speaker']
    # Match Wrong Medic's levels and peak headroom. Keep the narrator
    # slightly behind the characters without flattening individual phrases.
    x *= (.114 if who else .098) / np.sqrt(np.mean(active**2))
    x = pace(x, not who)
    fade = np.linspace(0, 1, 180)
    x[:len(fade)] *= fade
    x[-len(fade):] *= fade[::-1]
    x = np.pad(x, (720, 720))

    band = 'highpass=f=60'
    if cue.get('recording'):
        band = 'highpass=f=155,lowpass=f=4800'
    elif cue.get('wire'):
        band = 'highpass=f=115,lowpass=f=6500'
    voice = 'Sage' if not who else 'Cedar' if who == 'Beto' else 'Marin'
    speaker = 'Célia' if who == 'Celia' else who or 'Narrator'
    subprocess.run([
        'ffmpeg', '-y', '-loglevel', 'error', '-f', 'f32le', '-ar', str(rate), '-ac', '1', '-i', '-',
        '-af', band + ',alimiter=limit=0.78:level=0', '-c:a', 'libmp3lame', '-b:a', '128k',
        '-metadata', f'title=Second Shift · {speaker}',
        '-metadata', f'artist=OpenAI GPT-Realtime-2.1 · {voice} (AI-generated)',
        '-f', 'mp3', str(path),
    ], input=x.astype('<f4').tobytes(), check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('work', type=Path, help='directory containing <hash>.pcm files')
    parser.add_argument('--remaster', action='store_true', help='re-encode all available PCM')
    args = parser.parse_args()
    if not args.work.is_dir():
        parser.error(f'Directory not found: {args.work}')
    script = json.loads(subprocess.check_output(['node', '--experimental-strip-types', 'story/voiceScript.ts'], cwd=root))
    written = ready = 0
    destination.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination) as staging:
        for name, cue in script.items():
            key = name.split('-')[-1]
            raw = args.work / (key + '.pcm')
            out = destination / ('r1-' + key + '.mp3')
            if raw.is_file():
                # Timestamp the asset with the source it represents. A retake
                # arriving during encoding will be picked up on the next pass.
                modified = raw.stat().st_mtime_ns
                if args.remaster or not out.exists() or not out.stat().st_size or modified > out.stat().st_mtime_ns:
                    temp = Path(staging) / out.name
                    master(raw.read_bytes(), cue, temp)
                    os.utime(temp, ns=(modified, modified))
                    temp.replace(out)
                    written += 1
            if out.is_file() and out.stat().st_size:
                ready += 1
    print(f'Mastered {written} cues · {ready}/{len(script)} available', flush=True)


if __name__ == '__main__':
    main()
