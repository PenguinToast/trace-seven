"""E1276. Validate the retained Ascent handoff without retiring any files.

Ascent already retires unscored checkpoints online. Keep all four staging
bases, including the Reach endpoints used by the new matched learners.
The stream controller measures free space after this check, immediately
before staging. Reattaching to deployed work needs no second reservation.
"""
from pathlib import Path

import ascent_plan as source
import ascent_results
import ascent_space as prior
from closed_generations import _regular
from expired_inputs import _read
from response_follow import verify_prior
import sequence_follow as pilot
import stream_follow as follow
from stream_follow import check, d
import stream_space as space


BASES = (source, *prior.BASES[:3])


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [root.name for root, _ in bases] == [space.ASCENT, space.STITCH, space.REACH, space.MIXED],
          'Changed Sequence staging bases')


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    """Recheck the verified predecessor under the new exclusive claim."""
    guard()
    check(folder.parent == Path('.neural', space.SEQUENCE).absolute() == pilot.plan.TARGET.absolute()
          and key and key == pilot.plan.LAUNCH and after == source.TARGET.absolute()/pilot.ATTEMPT
          and lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2,
          'Wrong Sequence successor or Ascent assignment')
    token = _read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['claimed'] == str(folder/'claimed.json')
          and token['campaign'] == d.digest(_regular(folder/'selection.json'))
          and token['sha256'] == d.digest(_regular(folder/'claimed.json')) == d.digest(_regular(after/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and d.digest(_regular(after/'selection.json')) == pilot.SELECTION
          and _read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
          'Changed Sequence claim or Ascent deployment')
    # staging_bases authenticates the adjacent selection and every earlier
    # package. Reject a shortened chain before attempting any delta upload.
    check_bases(follow.staging_bases(folder, receipt, lease['id'], after))
    verify_prior(after/'ascent.verified.json', ascent_results.report)
    guard()
    check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
          and d.devices(ssh, lease['gpu']) == devices and d.v.watching(receipt),
          'Changed Sequence worker or supervision')
    check(space.LIVE_BYTES >= 7_000_000_000 and space.upload_limit(space.SEQUENCE) == 2_000_000_000,
          'Changed Sequence training or upload reserve')
    guard()
