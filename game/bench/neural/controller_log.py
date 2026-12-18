"""Read the protocol portion of a dual-worker log on the trusted operator.

The old Windows console can precede the first launch with arbitrary localized
diagnostics. Skip only that preamble. Decode everything from the launch
through terminal receipts strictly, never substituting damaged bytes.
"""
from codecs import BOM_UTF8


def launches(controller):
    active = False
    with controller.open('rb') as stream:
        for i, line in enumerate(stream):
            if not i:
                line = line.removeprefix(BOM_UTF8)
            if not active:
                if not line.startswith(b'dual plan '):
                    continue
                active = True
            yield line.decode('utf-8').rstrip('\r\n')
