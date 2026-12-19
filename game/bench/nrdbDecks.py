"""Download published NetrunnerDB v3 lists to a local directory. No account is needed.

Run python3 -B bench/nrdbDecks.py /tmp/nrdb-tour again to resume.
Use a new directory for a fresh sample. card_slots includes the identity.
"""

import gzip
import json
import sys
import time
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
from http.client import IncompleteRead
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen

API = "https://api.netrunnerdb.com/api/v3/public/decklists"
SIZE = 1000


def fetch(number):
    params = {
        "fields[decklists]": "identity_card_id,card_slots,name,side_id,created_at",
        "sort": "created_at,id",
        "page[size]": SIZE,
        "page[number]": number,
    }
    request = Request(API + "?" + urlencode(params), headers={
        "User-Agent": "TraceSeven-AI-Benchmark/1.0",
        "Accept-Encoding": "gzip",
    })
    for attempt in range(6):
        time.sleep(2)
        try:
            with urlopen(request, timeout=90) as response:
                body = response.read()
                if response.headers.get("Content-Encoding") == "gzip":
                    body = gzip.decompress(body)
                return json.loads(body)
        except (URLError, TimeoutError, ConnectionError, IncompleteRead) as error:
            delay = 10 * 2 ** attempt
            if isinstance(error, HTTPError):
                if error.code != 429 and error.code < 500:
                    raise
                retry = error.headers.get("Retry-After")
                if retry:
                    after = int(retry) if retry.isdigit() else parsedate_to_datetime(retry).timestamp() - time.time()
                    delay = max(delay, after)
            if attempt == 5:
                raise
            print(f"Page {number} failed, retrying after {delay:.0f}s ({error})", flush=True)
            time.sleep(delay)


def compact(item):
    a = item["attributes"]
    return dict(id=item["id"], identity=a["identity_card_id"], cards=a["card_slots"],
                name=a["name"], side=a["side_id"], date=a["created_at"])


def download(directory):
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / "decks.jsonl"
    meta = directory / "decks.meta.json"
    count = json.loads(meta.read_text())["count"] if meta.exists() else None
    seen = set()
    last = ("", "")

    def remember(row):
        nonlocal last
        key = (row["date"], row["id"])
        if key <= last or row["id"] in seen:
            raise ValueError("Duplicate or unordered ID. Use a fresh directory if the source changed.")
        seen.add(row["id"])
        last = key

    if path.exists():
        if count is None:
            raise ValueError("Existing output without snapshot metadata.")
        with path.open(encoding="utf-8") as data:
            for line in data:
                remember(json.loads(line))

    # Stop at the initial population even if new lists appear during the download.
    while count is None or len(seen) < count:
        page, skip = divmod(len(seen), SIZE)
        result = fetch(page + 1)
        total = result["meta"]["stats"]["total"]["count"]
        if count is None:
            count = total
            meta.write_text(json.dumps(dict(source=API, count=count,
                                            utc=datetime.now(timezone.utc).isoformat())) + "\n")
        take = min(SIZE, count - SIZE * page)
        if total < count or len(result["data"]) < take:
            raise ValueError("Missing lists. Start a fresh snapshot.")
        rows = [compact(item) for item in result["data"][:take]]
        if skip and rows[skip - 1]["id"] != last[1]:
            raise ValueError("Partial page changed since last download.")
        for row in rows[skip:]:
            remember(row)
        with path.open("a", encoding="utf-8") as output:
            output.writelines(json.dumps(row, separators=(",", ":")) + "\n" for row in rows[skip:])
        print(f"{len(seen)}/{count} published lists", flush=True)
    if len(seen) != count:
        raise ValueError("Wrong snapshot count.")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Use python3 -B bench/nrdbDecks.py /tmp/nrdb-tour")
    download(Path(sys.argv[1]))
