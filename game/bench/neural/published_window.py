"""Read a published sparse archive, without claiming a job or loading checkpoints."""
from hashlib import file_digest

from cloud_queue import window_validator
from dual_report import digest, require
import heads_replicates as heads
import window_archive


def read(attempt, job):
    files, manifest, sha, _ = read_with_hashes(attempt, job)
    return files, manifest, sha


def read_with_hashes(attempt, job):
    """Expose committed member digests from the same checked archive read."""
    name = job['name']
    path = attempt/(name+'.tar.gz')
    manifest = window_validator(job).validate(path, job)
    count = manifest['count']
    with path.open('rb') as source:
        sha = file_digest(source, 'sha256').hexdigest()
    # Publication can race the reader. Require the same bytes, including
    # the validated marker set, on readback through the bounded reader.
    prefix = name+(' completed ' if manifest['terminal'] else ' backed up ')
    log = (attempt/'campaign.log').read_text().splitlines()
    # A recovered terminal receipt reports zero *new* markers. The full count
    # comes from the validated terminal manifest bound to the identical SHA.
    allowed = {str(count)}
    if manifest['terminal']:
        allowed.add('0')
    records = (line.removeprefix(prefix).split() for line in log if line.startswith(prefix))
    require(any(len(row) == 4 and row[1] in allowed and row[2] == sha for row in records),
            'Unpublished snapshot')
    files, physical = heads.read_archive(path, job, sha, extended=True, curve=True)
    require(files['window.json'] == window_archive.encode(manifest), 'Snapshot changed while reading')
    return files, manifest, sha, physical


def remaining(manifest, builds, after=None):
    """Match a successful audit to the same simulator and exact alternating receipt prefix."""
    count = manifest['count']
    keys = [f'lane{i%2}/{i//2:04d}' for i in range(count)]
    require(count > 0 and set(keys) == manifest['markers'].keys(), 'Missing alternating receipt')
    state = digest(window_archive.encode([manifest['job_sha256'], manifest['initial'], builds]))
    skip = 0 if after is None else None
    for i, key in enumerate(keys):
        state = digest(window_archive.encode([state, key, manifest['markers'][key]]))
        if state == after:
            skip = i+1
    require(skip is not None, 'Previous recovery check does not match this build or snapshot prefix')
    return keys[skip:], state
