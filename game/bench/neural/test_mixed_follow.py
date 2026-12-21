"""Exercise the isolated E1205 worker→archive path and retained-lease gate."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as cloud
import mixed_follow as controller
from mixed_follow import follow, plan, previous, prior, space
from response_plan import canonical
import test_response_follow as fixtures


class MixedFreeze(unittest.TestCase):
    # Exercise precisely the same command harness and store as E1189.
    update = fixtures.ResponseFreeze.update
    freeze = fixtures.ResponseFreeze.freeze

    def setUp(self):
        with patch.object(fixtures, 'plan', plan):
            fixtures.ResponseFreeze.setUp(self)

    def test_resume_boundary_and_verifier_select_the_mixed_assignment(self):
        item = self.freeze()
        self.update(1)
        self.assertEqual(item, self.freeze())
        self.assertEqual(self.freeze(step=2, count=1).metadata['count'], 2)
        archive = self.job.archive
        data = (self.worker/item.name).read_bytes()
        self.store.objects[archive._payload(dict(step=1, sha256=item.digest))] = data
        with patch.object(controller, 'recover', side_effect=ValueError('wrong mixed checkpoint')) as restore, \
                patch.object(prior, 'recover') as specialist:
            with self.assertRaisesRegex(ValueError, 'wrong mixed checkpoint'):
                cloud._accept(self.job, item)
            self.assertEqual(restore.call_args.args[1:], (item.job, 1, False))
            specialist.assert_not_called()
        self.assertNotIn(archive._key(1), self.store.objects)
        self.assertFalse((self.job.folder/(item.job+'.tar.gz')).exists())

    def test_cannot_cross_bind_arms_or_publish_oversized_checkpoint(self):
        self.assertEqual(cloud.freeze_bound(self.job), 256 << 20)
        with self.assertRaises(ValueError):
            self.job.check(replace(self.freeze(), size=(256 << 20)+1))
        with patch.object(cloud, 'execute') as execute:
            for job in (replace(self.job, key=prior.plan.LAUNCH), replace(self.job, index=1),
                        replace(self.job, slot=0), replace(self.job, spec=prior.plan.jobs()[3])):
                with self.assertRaises(ValueError):
                    cloud.freeze(None, job, 1, 0, False)
            execute.assert_not_called()

    def test_wrong_replicate_cannot_publish_even_with_matching_history_length(self):
        result = dict(training=dict(runner='r', second_runner='s', schedule_sha256='a'*64,
                                    replicate=int(self.job.spec['args'][2])))
        with patch.object(prior, 'recover_with', return_value=result) as reader:
            controller.recover('path', self.job.name, 1, False)
            self.assertEqual(reader.call_args.args[:2], (plan, 'mixed_restore.py'))
            result['training']['replicate'] ^= 1
            with self.assertRaisesRegex(ValueError, 'assignment'):
                controller.recover('path', self.job.name, 1, False)


class MixedHandoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = plan.TARGET.absolute()/('attempt-'+'e'*32)
        self.folder.mkdir(parents=True)
        self.after = previous.plan.TARGET.absolute()/controller.ATTEMPT
        self.after.mkdir(parents=True)
        self.instance = space.shared_failed.INSTANCE
        self.receipt = Path.cwd()/'lease.json'
        self.receipt.write_bytes(canonical(dict(id=self.instance, gpus=2, hourly_limit=.9)))

    def test_only_one_verified_grow_predecessor(self):
        pinned = dict(sha256=controller.SELECTION, plan=previous.protocol().launch)
        with patch.object(follow, 'predecessor', return_value=pinned), patch.object(follow, 'check_bases'):
            args = self.folder, self.receipt, self.instance, self.after
            self.assertEqual(controller.contract(*args), (self.after/'grow.verified.json', previous.report))
            self.assertEqual(space.upload_limit(self.folder.parent.name), 8 * (256 << 20))
            pinned['sha256'] = 'a'*64
            with self.assertRaisesRegex(ValueError, 'assignment'):
                controller.contract(*args)

    def test_transfer_and_prior_evidence_gates_precede_any_claim(self):
        proof = self.after/'grow.verified.json'
        proof.write_bytes(canonical(dict(games=414720)))
        reader = Mock(return_value=json.loads(proof.read_bytes()))
        with patch.object(controller, 'inputs'), patch.object(controller, 'contract', return_value=(proof, reader)), \
                patch.object(follow.d.lease, 'available', return_value=True), \
                patch.object(follow.d.v, 'watching', return_value=True), \
                patch.object(follow.d.v, 'project_deadline', return_value=float('inf')), \
                patch.object(controller.peer, 'room', return_value=9_999_999_999), \
                patch.object(follow, 'acquire') as acquire:
            args = self.folder, self.receipt, plan.LAUNCH, self.instance, None
            with self.assertRaisesRegex(ValueError, 'admission'):
                follow.run(*args, after=self.after, quoted=True)
            proof.write_bytes(canonical(dict(games=0)))
            with self.assertRaisesRegex(ValueError, 'evidence'):
                follow.run(*args, after=self.after, quoted=True)
            acquire.assert_not_called()
