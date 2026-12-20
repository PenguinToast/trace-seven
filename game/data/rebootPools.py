"""Rebuild the pinned Reboot pool from printed designs. See ../REBOOT.md."""
import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
BOOSTERS = [
    "Reflections", "Mind and Mayhem", "Style and Slander",
    "Equity and Eternity", "Fate and Freedom", "New Normal",
]
# These booster reprints use the same design and NSG text as the earlier cards.
REPRINTS = {
    "50007": "high_stakes_job", "50011": "nyashia", "50012": "psych_mike",
    "50018": "ravana_1_0", "51006": "magnet", "51012": "amani_senai",
    "52002": "ultraviolet_clearance", "52012": "self_growth_program",
    "52030": "ubax", "53002": "fairchild_2_0", "53019": "exploit",
    "54012": "guinea_pig",
}


def read(name):
    return json.loads((HERE / (name + ".json")).read_text())


def snapshot(originals, additions):
    all_names = read("setIndex")["names"]
    codes = {}
    packs = {}
    base = {}
    for cid, rows in read("poolPrintings").items():
        for row in rows:
            code = row["code"]
            if "01000" < code < "10000":
                codes[code], packs[code] = cid, row["set"]
    for row in originals.values():
        code = row["code"]
        if "01000" < code < "10000":
            codes[code], packs[code] = row["id"], row["set"]
    assert len(codes) == 813
    for i, name in enumerate(BOOSTERS):
        pack = "reboot_rb" + str(i + 1)
        all_names[pack] = name
        for pos in range(1, 9 if i == 5 else 31):
            packs[str(50000 + 1000 * i + pos)] = pack
    codes.update(REPRINTS)

    # The extra entries represent flips and the copy created by Iris Capital.
    reverses = {"53031"} | {str(code) for code in range(59001, 59014)}
    faces = {f["title"]: f for card in additions for f in card["faces"]}
    for card in additions:
        cid, code = card["id"], card["code"]
        assert cid.startswith("reboot_") and cid not in originals, cid
        assert card["art"] == f"/historical/en/{code}.svg", cid
        for i, face in enumerate(card["faces"], 1):
            assert face["art"] == f"/historical/en/{code}/{i}.svg", cid
        if code in reverses:
            assert faces[card["title"]]["text"] == card["text"], cid
            reverses.remove(code)
            continue
        if card["title"].endswith(" (Reboot)"):
            before = originals[cid[len("reboot_"):]]
            base[cid] = before["id"]
            assert card["title"] == before["title"] + " (Reboot)", cid
            assert card["subtypes"] == before["subtypes"], cid
            assert all(face["title"].endswith(" (Reboot)") for face in card["faces"]), cid
        if code.startswith("7"):
            code = "0" + code[1:]
            assert codes[code] == base[cid], cid
        else:
            assert code not in codes, cid
        assert packs[code] == card["set"], cid
        codes[code] = cid
    assert not reverses
    assert len(set(codes.values())) == len(codes) == 971
    assert len(base) == 501 and not set(base.values()).intersection(codes.values())
    assert set(packs) == set(codes)
    codes = dict(sorted(codes.items()))
    sets = {}
    for code, cid in codes.items():
        sets.setdefault(packs[code], []).append(cid)
    pool = dict(id="reboot-new_normal", family="reboot", name=BOOSTERS[-1],
                date="2025-12-30", sets=list(sets), count=len(codes), list="", lists=[""])
    return dict(names={pack: all_names[pack] for pack in sets}, sets=sets,
                codes=codes, base=base, pools=[pool])


def audit(source, cards, snapshot):
    """Cross-check an independent RetekiDB export without importing its text."""
    rows = {r["code"]: r for r in json.loads(source.read_text())["data"]
            if r["pack_code"] != "draft"}
    assert set(rows) == set(snapshot["codes"]), "RetekiDB card pool changed"
    fields = dict(cost="cost", strength="strength", link="base_link",
                  memory="memory_cost", trash="trash_cost", advancement="advancement_cost",
                  points="agenda_points", unique="uniqueness", copies="deck_limit",
                  minSize="minimum_deck_size", limit="influence_limit", influence="faction_cost")
    for code, cid in snapshot["codes"].items():
        row, card = rows[code], cards[cid]
        assert card["type"] == row["type_code"] and card["side"] == row["side_code"], cid
        assert card["faction"] == row["faction_code"].replace("-", "_"), cid
        for field, external in fields.items():
            value = row.get(external, 0 if field in ("minSize", "link") else None)
            if field == "copies" and cid == "reboot_marcus_batty":
                assert "Limit 1 per deck." in row["text"]
                value = 1
            if field == "influence" and card["type"] in ("agenda", "identity") and not value:
                assert not card[field], cid
                continue
            assert value == card[field], (cid, field, value, card[field])
    print("RetekiDB membership and printed values verified.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--reteki", type=Path, help="RetekiDB /api/2.0/public/cards response")
    args = parser.parse_args()
    originals = {c["id"]: c for name in ("cards", "historicalCards") for c in read(name)}
    additions = read("rebootCards")
    by_id = {c["id"]: c for c in additions}
    assert len(by_id) == len({c["code"] for c in additions}) == len(additions)
    data = snapshot(originals, additions)
    if args.reteki:
        audit(args.reteki, {**originals, **by_id}, data)
    path = HERE / "rebootPools.json"
    if path.exists() and read("rebootPools") != data:
        raise SystemExit("Saved Reboot edition changed. Add a new edition for new pool rules.")
    content = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
    if args.check:
        if content != path.read_text():
            raise SystemExit("Rebuild rebootPools.json with data/rebootPools.py")
    else:
        path.write_text(content)
    print("Verified Reboot through New Normal.")


if __name__ == "__main__":
    main()
