"""Identify corrected English panels on the supplied NetrunnerDB scans.

Pass the extracted netrunner-cards-json revision
c40fc39f96e87ea693c83ac5cd2fb19052c031fc (October 2018) as the argument.
This comparison uses its English pack records only. Those records already
include some FFG errata. A tagged erratum forces a rules replacement unless
it affected only the unique symbol. The exceptions below follow the supplied
scans and FFG FAQ 4.2, section 2.
"""
from hashlib import sha256
from html import unescape
import json
from pathlib import Path
import re
import sys
import tarfile

here = Path(__file__).resolve().parent
packs = sorted((Path(sys.argv[1]) / "pack").glob("*.json"))
digest = sha256(b"".join(p.read_bytes() for p in packs)).hexdigest()
if digest != "47b0fc36144a88176b97fa7dc6cbbdfc03cf25bd2874f4606659318e95de402e":
    raise ValueError("Unexpected October 2018 English card records: " + digest)

printed = {c["code"]: c for p in packs for c in json.loads(p.read_text())}
enabled = set(json.loads((here / "historicalRules.json").read_text()))
cards = [c for c in json.loads((here / "historicalCards.json").read_text()) if c["id"] in enabled]
corrections = {}


def wording(text):
    text = re.sub(r"<trace>trace (\w+)</trace>", r"Trace[\1].", text or "", flags=re.I)
    text = unescape(re.sub(r"<[^>]*>", "", text)).casefold()
    text = text.translate(str.maketrans("’“”–—", "'\"\"--"))
    return " ".join(text.split())


def types(names):
    return {s.casefold().replace("ï", "i").replace("-", " ") for s in names if s}


for c in cards:
    key = c["code"]
    # These two teaching faces have no record in the 2018 data. Both
    # printed faces already have the current rules and stats.
    if key in ("14010", "14011"):
        continue
    old = printed[key]
    fields = []
    for field, name in [
        ("minSize", "minimum_deck_size"), ("limit", "influence_limit"),
        ("link", "base_link"), ("advancement", "advancement_cost"),
        ("points", "agenda_points"), ("memory", "memory_cost"),
        ("strength", "strength"), ("trash", "trash_cost"),
        ("influence", "faction_cost"), ("cost", "cost"),
    ]:
        before = old.get(name)
        if before is None and c[field] == 0 and field in ("minSize", "link", "influence"):
            continue
        if before != c[field]:
            raise ValueError(f"Review changed printed {field} on {key}")

    # Patchwork and Mâché already have diamonds on the scans. Wireless
    # Net Pavilion and Museum of History received theirs after printing.
    unique = {"22004": True, "22018": True, "08108": False, "10019": False}.get(key, old["uniqueness"])
    if unique != c["unique"] or wording(old["title"]) != wording(c["title"]):
        fields.append("title")
    subtypes = types((old.get("keywords") or "").split(" - "))
    if key in ("12021", "12102"):  # Both scans print Cybernetics.
        subtypes = {"cybernetics"}
    if old["type_code"] != c["type"] or subtypes != types(c["subtypes"]):
        fields.append("type")

    text = old.get("text") or ""
    if key in ("08108", "10019"):
        text = text.split("<errata>")[0]
    # The 2018 database put every face in the front text field.
    if key == "08012":
        front, *backs = re.split(r"\nThe (?:Brewery|Tank|Greenhouse): ", text)
    elif key == "09001":
        front, *backs = text.split("\nFlip side:\n")
    else:
        front, backs = text, []
    if wording(front) != wording(c["text"]):
        fields.append("rules")
    if fields:
        corrections[key] = fields
    if len(backs) != len(c["faces"]):
        raise ValueError("Review extra faces for " + key)
    for i, face in enumerate(c["faces"]):
        if wording(backs[i]) != wording(face["text"]):
            corrections[f"{key}/{i + 1}"] = ["rules"]

rows = [f'  "{key}": {json.dumps(value)}' for key, value in sorted(corrections.items())]
(here / "historicalOverprints.json").write_text("{\n" + ",\n".join(rows) + "\n}\n")

# Preserve the authored captions and recover English flavor for every
# face. Biotech's front record combines its three distinct backs.
path = here / "historicalCaptions.json"
previous = json.loads(path.read_text())
authored = {"08100", "09045", "12061"}
captions = {k: previous[k] for k in authored}
raw = here.parents[1] / "library/raw"
metadata = raw / "netrunnerdb-cards.json"
flavor = {c["code"]: c.get("flavor", "") for c in json.loads(metadata.read_text())["data"]}
flavor.update({
    "08012": "",
    "08012/1": "The vats in Building C can create—and destroy—life itself.",
    "08012/2": "The best and brightest genengineers spend their days in the Tank dreaming up a better world.",
    "08012/3": "The Greenhouse was built to enhance natural beauty.",
    "09001/1": "",
})


def caption(value):
    return unescape(re.sub(r"<[^>]*>|\{/?i\}", "", value or "")).strip().replace("[subroutine]", "↳")


def letters(value):
    return re.sub(r"\W", "", value.casefold())


for c in cards:
    for i in range(1 + len(c["faces"])):
        key = c["code"] + (f"/{i}" if i else "")
        if key in captions:
            continue
        text = caption(flavor[key])
        # Design credits occupy separate panels on the original scans.
        if text and not text.startswith("Designed by "):
            captions[key] = {"en": text}

# Flavor belongs to the printing. Ignore packs that copied English into
# empty translation fields, including copies with different punctuation.
codes = {c["code"] for c in cards} - authored
with tarfile.open(raw / "netrunner-cards-json-dd06164a.tar.gz", "r|gz") as archive:
    for entry in archive:
        m = re.fullmatch(r"[^/]+/translations/([^/]+)/pack/[^/]+\.json", entry.name)
        if not m:
            continue
        locale = m[1].replace("zh-hans", "zh-Hans")
        for row in json.load(archive.extractfile(entry)):
            code = row["code"]
            text = caption(row.get("flavor"))
            if code not in codes or not text:
                continue
            if code == "08012":
                # Biotech's Chinese printing data lists the Greenhouse before the Tank.
                order = {"de": (1, 2, 3), "zh-Hans": (1, 3, 2)}[locale]
                faces = {f"{code}/{i}": re.split("[:：]", line, 1)[1].strip()
                         for i, line in zip(order, text.splitlines())}
            else:
                faces = {code: text}
            for key, value in faces.items():
                source = caption(flavor[key])
                if not source or source.startswith("Designed by ") or letters(value) == letters(source):
                    continue
                captions.setdefault(key, {})[locale] = value

# Correct typos in the supplied Noise captions.
captions["01001"].update({
    "fr": '"Regarde ça. Tu vas rire."',
    "it": "\"Sta' a guardare. Sarà divertente.\"",
    "ko": '"이것 좀 봐. 재밌어질 거야."',
})
# Keep subsequent editorial fixes and translations of these printings.
for key, row in previous.items():
    if captions.get(key, {}).get("en") != row["en"]:
        raise ValueError("Review translations for changed flavor text: " + key)
    for locale, value in captions[key].items():
        row.setdefault(locale, value)
    captions[key] = row
locales = {"en"} | {p.stem for p in (here / "languages").glob("*.json")}
for key, row in captions.items():
    if any(not row.get(locale, "").strip() for locale in locales):
        raise ValueError("Missing flavor translations: " + key)
path.write_text(json.dumps(dict(sorted(captions.items())), indent=2, ensure_ascii=False) + "\n")
