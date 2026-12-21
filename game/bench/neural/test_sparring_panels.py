"""Final, complete and unchanged training evidence is required for evaluation."""
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import sparring_panels as panels
from response_plan import canonical, digest


class AdmissionTest(unittest.TestCase):
    def test_requires_all_four_verified_immutable_learners(self):
        with TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            path = root/'attempt'
            path.mkdir()
            (path/'selection.json').write_bytes(b'selected')
            names = ['response-'+str(i) for i in range(4)]
            plan = SimpleNamespace(TARGET=root, LAUNCH='fixed', jobs=lambda: [dict(name=n) for n in names])
            self.enterContext(patch.dict(panels.STUDIES, response=(plan, digest(b'selected'))))
            records = {}
            for name in names:
                data = name.encode()
                (path/(name+'.tar.gz')).write_bytes(data)
                records[name] = dict(name=name, count=40, terminal=True, archive=digest(data))
            proof = dict(learners=records, games=69120, plan='fixed', controls=panels.mixed_grid.CONTROLS)
            def publish():
                raw = canonical(proof)
                (path/'response.verified.json').write_bytes(raw)
                return digest(raw)
            self.assertEqual(publish(), panels.receipt('response', path))
            for change in (dict(terminal=False), dict(count=39), dict(name=names[1])):
                with patch.dict(records[names[0]], change):
                    publish()
                    with self.assertRaisesRegex(ValueError, 'archive'):
                        panels.receipt('response', path)
            with patch.dict(records):
                del records[names[2]]
                publish()
                with self.assertRaisesRegex(ValueError, 'Incomplete'):
                    panels.receipt('response', path)
            publish()
            (path/(names[-1]+'.tar.gz')).write_bytes(b'new')
            with self.assertRaisesRegex(ValueError, 'archive'):
                panels.receipt('response', path)
            (path/'selection.json').write_bytes(b'new')
            with self.assertRaisesRegex(ValueError, 'deployment'):
                panels.receipt('response', path)
