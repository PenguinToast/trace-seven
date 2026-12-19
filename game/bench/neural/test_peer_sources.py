"""Peer assignments and archive staging with inert bytes only."""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peer_sources as peers
from queue_warm import PAST_SHA
import warm_rate


class PeerEvidence(unittest.TestCase):
    def test_all_intermediate_rounds_must_be_teacher_free_and_audited(self):
        files = {
            'queue.json': json.dumps(dict(worker=warm_rate.ORIGINAL, past=PAST_SHA, parent=warm_rate.FULL)),
            'experiment.json': json.dumps(dict(initial=warm_rate.TRANSFER, parent=warm_rate.FULL,
                                               teacher_free=True, profile='v9-pass')).encode(),
        }
        for lane in ('lane0', 'lane1'):
            for i in range(40):
                log = [dict(verified=432), dict(iteration=i, teacher_free=True, games=432),
                       dict(effective_lr=warm_rate.BASE)]
                files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=log))
        peers._lineage(files, None)
        key = 'lane1/0021.ready.json'
        for index, changed in [(1, dict(teacher_free=False)), (0, dict(verified=431))]:
            row = json.loads(files[key])
            row['log'][index].update(changed)
            with self.subTest(changed=changed), self.assertRaisesRegex(ValueError, 'lane1/0021'):
                peers._lineage({**files, key: json.dumps(row)}, None)

    def test_only_measured_endpoints_of_the_right_age_can_enter_the_pool(self):
        devices = []
        for i, (name, seal) in enumerate(peers.ARCHIVES.items()):
            endpoints = {f'lane{j}': peers.PEERS[2*i+j] for j in range(2)}
            devices.append(dict(
                job=name, archive=seal, initial=warm_rate.TRANSFER, detail='exp',
                seeds=peers.SEEDS[2*i:2*i+2], endpoints=endpoints,
                window=dict(measured={k+'/0039.pt': v for k, v in endpoints.items()}),
                training={k: dict(updates=40, epochs=2, games=17280) for k in endpoints},
                coverage={k: dict(backward=peers.ADAM_STEPS[2*i+j]) for j, k in enumerate(endpoints)}))
        self.assertEqual(tuple(r['checkpoint'] for r in peers._peers(devices)), peers.PEERS)
        for reserved in (PAST_SHA, warm_rate.PARENTS[673]['checkpoint'], peers.PEERS[1]):
            with patch.object(peers, 'PEERS', (reserved, *peers.PEERS[1:])), self.assertRaisesRegex(
                    ValueError, 'Repeated peer'):
                peers._peers(devices)
        for field, key, value in [(devices[1]['coverage']['lane1'], 'backward', peers.ADAM_STEPS[-1]-1),
                                  (devices[0]['window']['measured'], 'lane0/0039.pt', peers.PEERS[1])]:
            with patch.dict(field, {key: value}), self.assertRaisesRegex(ValueError, 'Wrong E449 peer'):
                peers._peers(devices)


class PeerStage(unittest.TestCase):
    def setUp(self):
        root = TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.attempt = Path(root.name).resolve()
        self.dest = self.attempt/'peers'
        self.dest.mkdir()
        self.data = tuple(f'example-{i}'.encode() for i in range(4))
        hashes = tuple(sha256(blob).hexdigest() for blob in self.data)
        self.enterContext(patch.object(peers, 'PEERS', hashes))
        self.enterContext(patch.object(peers, 'verify', return_value=tuple(dict(checkpoint=h) for h in hashes)))
        self.enterContext(patch.dict(peers.ARCHIVES))
        for i, name in enumerate(peers.ARCHIVES):
            self.archive(name, self.data[2*i:2*i+2])

    def archive(self, name, pair):
        path = self.attempt/(name+'.tar.gz')
        with tarfile.open(path, 'w:gz') as archive:
            # Reverse member order and include a midpoint decoy.
            for lane, update, blob in [(1, 39, pair[1]), (0, 15, b'earlier'), (0, 39, pair[0])]:
                item = tarfile.TarInfo(f'.neural/{name}/lane{lane}/{update:04d}.pt')
                item.size = len(blob)
                archive.addfile(item, BytesIO(blob))
        peers.ARCHIVES[name] = sha256(path.read_bytes()).hexdigest()

    def test_exact_peer_order_and_no_overwrite(self):
        paths = peers.stage(self.attempt, self.dest)
        self.assertEqual(paths, tuple(self.dest/f'peer-{i}.pt' for i in range(4)))
        self.assertEqual(tuple(path.read_bytes() for path in paths), self.data)
        with self.assertRaisesRegex(ValueError, 'empty real peer directory'):
            peers.stage(self.attempt, self.dest)

    def test_bad_second_archive_leaves_the_destination_empty(self):
        peers.ARCHIVES['window-b'] = peers.ARCHIVES['window-a']
        with self.assertRaisesRegex(ValueError, 'Changed archive'):
            peers.stage(self.attempt, self.dest)
        self.archive('window-b', (self.data[2], b'changed'))
        with self.assertRaisesRegex(ValueError, 'peer bytes'):
            peers.stage(self.attempt, self.dest)
        self.assertEqual(list(self.dest.iterdir()), [])


if __name__ == '__main__':
    unittest.main()
