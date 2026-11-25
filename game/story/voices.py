"""Render missing Second Shift voice clips locally. See VOICES.md."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import subprocess
import time

import numpy as np
import onnxruntime as rt
from kokoro_onnx import Kokoro

root = Path(__file__).resolve().parent.parent
destination = root / 'public/voice'
models = {
    'kokoro-v1.0.onnx': '7d5df8ecf7d4b1878015a32686053fd0eebe2bc377234608764cc0ef3636a6c5',
    'voices-v1.0.bin': 'bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d',
}
# Common vocal timbre is important to the story. Pace, register and
# transmission quality distinguish the three women as the scene cuts.
cast = {
    '': ('bf_emma', 'en-gb', 1.00, 1.00),
    'Beto': ('am_michael', 'en-us', 0.97, 1.00),
    'Iara': ('af_heart', 'en-us', 0.98, 1.00),
    'Luz': ('af_heart', 'en-us', 0.91, 1.00),
    'Celia': ('af_heart', 'en-us', 1.00, 0.92),
}
pronunciations = {
    'Iara': 'jˈɑːɾə', 'Beto': 'bˈɛtu', 'Luz': 'lˈuːs', 'Célia': 'sˈɛljə',
    'Vale': 'vˈɑːli', 'São Paulo': 'sˌaʊ pˈaʊlu', 'Gil': 'ʒˈiw',
    'Jinteki': 'dʒɪntˈɛki', 'Haas': 'hˈɑːs', 'Bioroid': 'bˈaɪoʊɹˌɔɪd',
    'Bioroids': 'bˈaɪoʊɹˌɔɪdz', 'pão doce': 'pˈaʊ dˈoʊsi',
    'plaits': 'plˈæts', 'plaited': 'plˈætɪd',
}
names = re.compile(r"\b(" + "|".join(pronunciations) + r")\b('s)?", re.I)
ipa = {name.lower(): value for name, value in pronunciations.items()}


def phonemes(tokenizer, text, language):
    # Stress this isolated syllable so the initial consonant stays clear.
    if text == 'Two.':
        return 'tˈuː!'
    text = (text.replace('’', "'").replace('Dr.', 'Doctor').replace('Haas-Bioroid', 'Haas Bioroid')
            .replace('HQ', 'H Q').replace('NBN', 'N B N').replace('R&D', 'R and D'))
    # Placeholders let eSpeak preserve punctuation and sentence context.
    replacements = []

    def placeholder(match):
        name = match.group(1).lower()
        suffix = ('ɪz' if name in ('luz', 'haas') else 'z') if match.group(2) else ''
        replacements.append(ipa[name] + suffix)
        return 'kiwi'

    rendered = tokenizer.phonemize(names.sub(placeholder, text), language)
    pattern = r"k[ˈˌ]?iː?wiː?"
    if len(re.findall(pattern, rendered)) != len(replacements):
        raise ValueError((text, rendered))
    it = iter(replacements)
    return re.sub(pattern, lambda _: next(it), rendered)


def encode(path, line, audio, rate):
    # Level active speech, then soften peaks. Leave headroom for MP3 overshoot.
    active = audio[np.abs(audio) > 0.004]
    if len(active) == 0 or not np.isfinite(audio).all():
        raise ValueError(f'Silent or invalid synthesis for {path.stem}')
    gain = 0.12 / np.sqrt(np.mean(active**2))
    samples = 0.80 * np.tanh(audio * gain / 0.80)
    band = 'highpass=f=65'
    if line.get('recording'):
        band = 'highpass=f=170,lowpass=f=4400'
    elif line.get('wire'):
        band = 'highpass=f=125,lowpass=f=6200'
    tmp = path.with_suffix('.tmp')
    subprocess.run([
        'ffmpeg', '-y', '-loglevel', 'error', '-f', 'f32le', '-ar', str(rate), '-ac', '1',
        '-i', '-', '-af', band, '-ar', '24000', '-c:a', 'libmp3lame',
        '-b:a', '80k', '-f', 'mp3', str(tmp),
    ], input=samples.astype('<f4').tobytes(), check=True)
    tmp.replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('models', type=Path)
    parser.add_argument('--workers', type=int, default=4)
    parser.add_argument('--retake', nargs='+', help='re-record only the named keys')
    args = parser.parse_args()
    for name, digest in models.items():
        with (args.models / name).open('rb') as f:
            if hashlib.file_digest(f, 'sha256').hexdigest() != digest:
                raise ValueError(f'Unexpected model hash: {name}')
    rt.disable_telemetry_events()
    opts = rt.SessionOptions()
    opts.intra_op_num_threads = 3
    session = rt.InferenceSession(str(args.models / 'kokoro-v1.0.onnx'), opts,
                                  providers=['CPUExecutionProvider'])
    engine = Kokoro.from_session(session, str(args.models / 'voices-v1.0.bin'))
    voices = {name: engine.get_voice_style(name) for name, *_ in cast.values()}
    script = json.loads(subprocess.check_output(
        ['node', '--experimental-strip-types', 'story/voiceScript.ts'], cwd=root))
    # Kokoro must never overwrite the current campaign's Realtime performances.
    script = {'a1-' + key.split('-')[-1]: line for key, line in script.items()}
    destination.mkdir(exist_ok=True)
    jobs = [(destination / (key + '.mp3'), line) for key, line in script.items()]
    if args.retake:
        if unknown := set(args.retake) - script.keys():
            raise ValueError(f'Unknown keys: {unknown}')
        jobs = [(path, line) for path, line in jobs if path.stem in args.retake]
    else:
        jobs = [(path, line) for path, line in jobs if not path.exists()]

    def record(job):
        path, line = job
        name, language, speed, pitch = cast[line['speaker']]
        speech = phonemes(engine.tokenizer, line['text'], language)
        audio, rate = engine.create(speech, voice=voices[name], speed=speed, is_phonemes=True)
        encode(path, line, audio, round(rate * pitch))
        return path.stem

    print(f'{len(jobs)} new clips, {len(script)} total', flush=True)
    start = time.monotonic()
    with ThreadPoolExecutor(args.workers) as pool:
        for i, key in enumerate(pool.map(record, jobs), 1):
            if i <= 5 or i % 25 == 0 or i == len(jobs):
                print(f'{i}/{len(jobs)} · {key} · {time.monotonic() - start:.1f}s', flush=True)


if __name__ == '__main__':
    main()
