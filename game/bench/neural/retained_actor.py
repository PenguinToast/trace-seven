"""E974. Write retained training bodies once into a size-sealed anonymous file.

Use the Windows operator's offline compiler. No shared paths, handles or
environment settings are installed in the real simulator or any live job.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mapped_actor as previous
from verified_referee import require

COMMIT = 'e00e7c135df84586e986f72329c1409d15fa2b3f'
SOURCE = 'f0e856b66c220db69441fcf37fc2fe5c27524e35e93415961e88526980dae9c1'


def hooks():
    channel = previous.CHANNEL.replace('trace7-e963', 'trace7-e974')
    channel = channel.replace('info.len() != 16 << 20',
                              '!(info.len() == 16 << 20 || info.len() == 2 << 30)')
    channel = channel.replace('Some(file)', 'Some((file, info.len()))')
    channel = channel.replace('let magic = MAGIC + 0x40000 * u32::from(channel.is_some())',
                              """let retained = matches!(channel, Some((_, len)) if len == 2 << 30);
        let mut offset = 0u64;
        let magic = MAGIC + 0x40000 * (u32::from(channel.is_some()) + u32::from(retained))""")
    send = previous.SEND.replace('Some(file)', 'Some((file, capacity))')
    send = send.replace('if len > 16 << 20', 'if len > 16 << 20 || offset + u64::from(len) > *capacity')
    send = send.replace('file.write_all_at(&buf[16..], 0).map_err(|e| e.to_string())?;',
                        """file.write_all_at(&buf[16..], offset).map_err(|e| e.to_string())?;
                if retained {
                    offset += u64::from(len);
                }""")
    require('let retained =' in channel and 'Some((file, info.len()))' in channel
            and 'offset +=' in send and '> *capacity' in send, 'Wrong retained-frame hooks')
    return channel, send


def sources():
    channel, send = hooks()
    return previous.sources(COMMIT, SOURCE, channel, send)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', metavar='SHA256')
    previous.main(parser.parse_args().check, files=sources(), study='map-e974')
