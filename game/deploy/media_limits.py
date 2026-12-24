"""Bounds for one static release and the public inventory shared by releases."""

MAX_MANIFEST = 32 * 1024**2
MAX_ASSETS = 200_000  # Logical routes, including the main and lazy browser files.
MAX_PUBLIC_OBJECTS = 3 * MAX_ASSETS  # Live, pending and candidate may have no shared keys.
PAGE_SIZE = 1000
# R2 may return fewer keys than requested. Bound requests as well as objects.
MAX_PAGES = 2 * ((MAX_PUBLIC_OBJECTS + PAGE_SIZE - 1) // PAGE_SIZE)


def inventory_bytes(extensions):
    # Each line is a SHA-256 hex digest, dot, extension and newline.
    return MAX_PUBLIC_OBJECTS * (64 + 1 + max(map(len, extensions)) + 1)
