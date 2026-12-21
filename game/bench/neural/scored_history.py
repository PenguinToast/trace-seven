"""Reopen four closed development panels using their signed-off local results.

CPU analysis only. Do not use this reader to admit a training update, release
a successor, choose a deployment or certify a new campaign. Verify previously
checked result hashes and all twelve physical checkpoints, then rebuild the
paired scores from raw game outcomes. Scratch files live only during read().
"""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import tarfile
from tempfile import TemporaryDirectory

from checkpoint_window import regular, require
from pooled_growth import LANES, MID, ROUNDS, panels, read


# Previously verified training receipts, sealed inputs and terminal development scores.
PINS = {
    'relay.verified.json': ('31e5fb567645c94354a808bf9a96ce097589e65a083cc8c877138d9b28227029',
                            'a2350c6e3316d3ffbc4b6ccea18fc078e63a6983c545fbee9b047e35ac90f7e9',
                            '690df80d79d400018e6db4aa4810347ec0d6383f9115547e43d494b725c2738d'),
    'stride.verified.json': ('e4462260266a833117b116baf5d502e365edbdbc63c012a12b7076524539eafd',
                             '4ca68bbbe1bb5be56591afa01c7e0652ad8e2aeccaa50ba8d3f60fdad9604d95',
                             'd28ceb9ed68bcc42550eabc9c903c1433fb8519f80393fc781ce01b78eed0f0c'),
    'credit.verified.json': ('9dafe8f373c111f80556babeed973ae754159430163c2cc1bc47ff3f48650b21',
                             '90698ce8c4f6bdf80683e4b3f3e27170d05a996d4f20c58b1aa310348e044f70',
                             '9c5707fbcad8a9613e86e4d87b4d2fde0f633f37ef420483185f25f74356aad6'),
    'cache.verified.json': ('144c3f735f5cbdf1fa975965cdfe4086cf173e25e7b677698e9bcc8d9567f01f',
                            '55e47265be2d5354a4bd04939e3b50f6c98df53fb6a953c30eea7bea81538487',
                            'cfad13d68ae7387027afb89fa7eaa94ca9e31309a17cc85ec3681a68dfb970e2'),
}


def recover(path, digest, members, root):
    """Only write member data under its expected content hash."""
    found = set()
    with regular(path).open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == digest, 'Changed historical archive')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as tar:
            for m in tar:
                if m.name in members:
                    require(m.isfile() and 0 < m.size <= 64 << 20 and m.name not in found,
                            'Invalid historical member')
                    found.add(m.name)
                    sha = members[m.name]
                    data = tar.extractfile(m).read()
                    require(sha256(data).hexdigest() == sha, 'Different historical weight')
                    panels.pin(root/(sha+'.pt'), data, sha)
    require(found == members.keys(), 'Missing historical weight')


def sources(field, end):
    stamp, inputs, expected = PINS[field.receipt]
    require(end == expected, 'Unknown terminal scores')
    result, = field.plan.TARGET.glob('attempt-*/'+field.receipt)
    raw = regular(result).read_bytes()
    scores = regular(field.root/f'through-{ROUNDS}.json').read_bytes()
    require(sha256(raw).hexdigest() == stamp and sha256(scores).hexdigest() == expected,
            'Historical reports changed')
    table = json.loads(scores)['panels']
    base = {path: table[job][lane+'-0']['sha'] for job, lane, path in field.plan.paths()}
    archives = {field.plan.TARGET/'inputs.tar.gz': (inputs, base)}
    for device, name in zip(json.loads(raw)['devices'], field.rule.SEEDS, strict=True):
        require(device['job'] == name and device['games'] == 207360, 'Wrong closed course')
        members = {}
        for age, key in [(MID, 'midpoints'), (ROUNDS, 'endpoints')]:
            for lane in LANES:
                sha = table[name][f'{lane}-{age}']['sha']
                require(sha == device[key][lane], 'Different scored weight')
                members[f'.neural/{name}/{lane}/{age-1:04d}.pt'] = sha
        archives[result.parent/(name+'.tar.gz')] = device['archive'], members
    require(len(archives) == 3 and len(base) == 4 and
            len({s for _, group in archives.values() for s in group.values()} | {field.plan.PAST_SHA}) == 13,
            'Missing or repeated checkpoint')
    return archives


def archived(field, end, *, age=ROUNDS):
    require(age in (0, MID, ROUNDS), 'Invalid panel age')
    with TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        root = Path(tmp)
        for path, (digest, members) in sources(field, end).items():
            recover(path, digest, members, root)
        return read(field, age, end if age == ROUNDS else None, weights=root)
