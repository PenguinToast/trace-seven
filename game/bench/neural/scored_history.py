"""Reopen seven closed development panels using their signed-off local results.

CPU analysis only. Do not use this reader to admit a training update, release
a successor, choose a deployment or certify a new campaign. archived() verifies previously
checked result hashes and all twelve physical checkpoints, then rebuilds the
paired scores from raw game outcomes. scores_only() checks historical scores
only. It cannot validate physical checkpoint bytes.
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
    'sweep.verified.json': ('dab24697d825e3fa2573a494052a2d3ce3aac8054ecf05c02de706abb5ca4d61',
                            '3bf810bf80a4b5150c7a0dd5bef5536258d93f4868e179409dc7243eb7afb013',
                            'ed2a13e2a9c03fa08d9362e08c035113c1922a008ade46bb42ad4db679e42e4a'),
    'sustain.verified.json': ('3bc90edfac338a3880ebf11fb90eb0b34859d29d73e595e7f3d8a08915c57fb7',
                              '97992327e8da14397c609fc7e009a9285c6cbb2d5e4c21fe795be0f57fb483c8',
                              '679cc11f31e2f1926e079d8d02ccdf0cf5b06afb930e4817d52a3e01cbb92ef6'),
    'grow.verified.json': ('ed47764421341a82d6ce62c813fd3278e38e634f1b12c802ca194d87b55f835c',
                           'b09c291f9aa4c11669e1ee4c393cb604f28ef70704f8a6f85255b7fc2ca27300',
                           '4417060350f1d9b093ee20bf2e82d00aaf7f127d3e13ad7039d7008c2f12f4d6'),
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


def _reports(field, end):
    stamp, _, expected = PINS[field.receipt]
    require(end == expected, 'Unknown terminal scores')
    result, = field.plan.TARGET.glob('attempt-*/'+field.receipt)
    raw = regular(result).read_bytes()
    scores = regular(field.root/f'through-{ROUNDS}.json').read_bytes()
    require(sha256(raw).hexdigest() == stamp and sha256(scores).hexdigest() == expected,
            'Historical reports changed')
    return result, json.loads(raw), json.loads(scores)


def sources(field, end):
    result, trained, scores = _reports(field, end)
    inputs = PINS[field.receipt][1]
    table = scores['panels']
    base = {path: table[job][lane+'-0']['sha'] for job, lane, path in field.plan.paths()}
    archives = {field.plan.TARGET/'inputs.tar.gz': (inputs, base)}
    for device, name in zip(trained['devices'], field.rule.SEEDS, strict=True):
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


# E1102. Relative paths and SHA-256 of the 48 original E859 outcome files,
# in device, age, lane and scorecard opponent order. No checkpoint recovery.
RELAY_OUTCOMES = '46ab7117eb9583f517e4cb5d2e52b7e5e76ea5f39063e8350b087b6ee31a4541'


# E1129 and E1235. Same ordered outcome hash for each later course.
OUTCOMES = {
    'sweep.verified.json': '69688fc1bfede29d78d0dbb5e146ef333a5162b8c8fcbe9f687b875a5605500d',
    'sustain.verified.json': '48495c3376a260226f04fd7b50d4022532a63aa3460d1e5356048bcdea229434',
    'grow.verified.json': '754fe0b2f445055b70a5085ee04bdd57a46722161544a0f26c644e48f3ade8b5',
    'stride.verified.json': '84ce4f32d7c4bd0b914085e4640e250b4a5a62d31744b42b080b87f927ab960b',
    'credit.verified.json': '337aedfbdafa3eb1816698bbe60fd61680a95fac02e066dc0bc732353dbde73a',
    'cache.verified.json': 'fb95f6e377d4b9479193e0772b19987b280ad07fdc6ba6881a46297527c0c0cc',
}


def _outcome_files(field, expected):
    from scorecard import FINAL
    digest = sha256()
    records_by_panel = {}
    for job in field.rule.SEEDS:
        for age in (0, MID, ROUNDS):
            for lane in LANES:
                folder = field.root/job/f'{lane}-{age}'
                records = records_by_panel[job, lane, age] = []
                for rival in FINAL:
                    path = regular(folder/(rival+'.jsonl'))
                    require(0 < path.stat().st_size <= 1 << 20, 'Unexpected historical score file size')
                    raw = path.read_bytes()
                    digest.update(path.relative_to(field.root).as_posix().encode()+b'\0'+sha256(raw).digest())
                    records.append(raw)
    require(digest.hexdigest() == expected, 'Changed historical game records')
    return records_by_panel


def _paired(games):
    """One control result per opening and opponent, reused by both policies and all ages."""
    require(len(games) == len({g.families for g in games}) == 144 and not any(g.capped for g in games),
            'Incomplete or capped historical grid')
    return [(g.families, g.identities, g.lists, g.labels,
             {k: v for k, v in g.winners.items() if 'net' not in k}) for g in games]


def relay_scores(end):
    """Analysis only. Rebuild E859 outcomes without claiming any archive or model is recoverable."""
    return scores_only(panels.study(relay=True), end)


def scores_only(field, end):
    """Validate published score grids without opening inputs, archives or learned weights."""
    from circuit_growth import report
    from scorecard import FINAL, load
    name = field.receipt.split('.')[0]
    require(field.receipt in PINS and tuple(field.rule.SEEDS) == (name+'-a', name+'-b'),
            'Unknown historical field')
    expected_files = RELAY_OUTCOMES if name == 'relay' else OUTCOMES[field.receipt]
    _, trained, proof = _reports(field, end)
    require(proof['linux_reference'] == field.plan.REFERENCE
            and len({v for c in proof['controls'].values() for v in c.values()}) == 8,
            'Changed historical reference or control grids')
    records = _outcome_files(field, expected_files)
    rows = {}
    for device, name in zip(trained['devices'], field.rule.SEEDS, strict=True):
        require(device['job'] == name and device['games'] == 207360, 'Wrong historical job')
        group = rows[name] = {}
        for age in (0, MID, ROUNDS):
            for lane in LANES:
                sha = proof['panels'][name][f'{lane}-{age}']['sha']
                expected = (device['training'][lane]['parent'] if not age else
                            device['midpoints' if age == MID else 'endpoints'][lane])
                require(sha == expected, 'Different historical policy')
                data = records[name, lane, age]
                settings, games, rivals = load((json.loads(line) for raw in data for line in raw.splitlines()),
                                              0, 144, False)
                if not group:
                    baseline, paired = settings, _paired(games)
                require(settings == dict(baseline, checkpoint=sha) and set(rivals) == set(FINAL)
                        and settings['pool'] == 'dev' and settings['deals'] == name+'-dev'
                        and settings['reference'] == proof['reference'] and settings['past'] == field.plan.PAST_SHA
                        and settings['controls'] == proof['controls'][name] and _paired(games) == paired,
                        'Changed historical settings, openings or controls')
                group[lane, age] = dict(sha=sha, games=games)
    result = report(rows, (0, MID, ROUNDS), proof['mean_gpu_hours_per_learner'], rule=field.rule)
    require(json.loads(json.dumps(result, allow_nan=False)) == proof['growth'], 'Historical growth mismatch')
    return proof, rows
