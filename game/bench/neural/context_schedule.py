"""E1047. Shared random tapes with different registered Runner combinations."""
from hashlib import sha256
import json
from pathlib import Path

START, ROUNDS, MID = 2152, 40, 16
SEEDS = {'context-a': (1571, 1571), 'context-b': (1579, 1579)}
TREATMENT = {'context-a': 1, 'context-b': 0}
OTHER_PATH = '.neural/study/runner-context.json'
WORKLOAD_BYTES = 16_597_124
SMOKE = {
    'context-a-0': 'a8550a45b4b130d58c280417c2daafd6a7ded9ab7198789beb1ccaae95dd459b',
    'context-a-1': '7d9e7246069d2512ce83b19dc112d61bb6443f41eec2a30b4375ecb3f89e4f95',
    'context-b-0': 'b29a06452b376c8ee84acb71e1a58d39de5f463790bc2672869f46e19b3b6306',
    'context-b-1': 'bb8d1b3fb8bbfc02ae0d607d5876810de9bad24c203e1b3c047fd2d51f0ec6e6',
}
FIELDS = {
    'control': (
        '2f068ed0d30a31dadc3227ee9b8bbebead2a97ee3967cc33b5d2c0bb74904e5d',
        '219073380c6490ecfa12e769e12a321afa60446a277b003c78c0e1c08014c869',
        '8b3ce998ae13bd70ba256c3ec084d126d4a8071aa4035dc73372e9ab491f83e4',
        '0e0833a3eea61330c6078a414e673c33ac549fbbda1785bb54ba73511bdb7c1b'),
    'context': (
        '978e707d8abda8a3bfe07d31fdd5d3a9a0ca676b9806c1646db6ca0c5b1591f5',
        '23c5e65d56e611fcc84646379dd220120e781809221a0a54f7eba28a02cdc199',
        'cda28bffe6820dbfc5b986ca2d72e5170f2565c7e21364839065cd812d86ac20',
        'f982b2c45779887f94629d8dd1162bbf22028fd9e74580776fdde9377031eb53'),
}
TABLE, OTHER = FIELDS['control'][0], FIELDS['context'][0]
ARMS = {f'{job}-{slot}': 'context' if slot == TREATMENT[job] else 'control'
        for job in SEEDS for slot in (0, 1)}
REGISTRATIONS = {label: FIELDS[arm][1] for label, arm in ARMS.items()}
WORKLOADS = {label: FIELDS[arm][2+list(SEEDS).index(label[:-2])] for label, arm in ARMS.items()}


def table(arm='control', *, generate=False):
    """Operator only. Regenerate from E1042 when the local input cache is absent."""
    expected = FIELDS[arm][0]
    path = Path('.neural/context-input-e1047')/(arm+'.json')
    if generate or not path.exists():
        from context_registration import build
        raw = build(arm)
    else:
        raw = path.read_bytes()
    if sha256(raw).hexdigest() != expected:
        raise ValueError('Changed Runner context table')
    return raw


def expand(label, raw):
    """Mirror the frozen Bun expander. Always verify all 40 rounds before sampling."""
    if sha256(raw).hexdigest() != FIELDS[ARMS[label]][0]:
        raise ValueError('Wrong context table for this arm')
    doc = json.loads(raw)
    decks = doc['decks']
    rounds = [dict(seed=f'{label[:-2]}-0/{i}/0', games=432, parallel=128,
                   pairs=[[decks[a], decks[b]] for a, b in row])
              for i, row in enumerate(doc['registrations'])]
    data = json.dumps(dict(rounds=rounds), ensure_ascii=False, separators=(',', ':')).encode()+b'\n'
    if len(data) != WORKLOAD_BYTES or sha256(data).hexdigest() != WORKLOADS[label]:
        raise ValueError('Changed training schedule')
    return data
