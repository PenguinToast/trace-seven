"""Index the supplied printing translations in on-demand locale packs.

The print/ namespace is regenerated. local/ overrides are edited in place.
Requires ICU uconv on PATH for Traditional Chinese.
"""
from pathlib import Path
import json
import tarfile
import re
import subprocess
import hashlib
import sys

root = Path(__file__).resolve().parent
cards = json.loads((root / 'historicalCards.json').read_text())
codes = {c['id']: c['code'] for c in cards}
aliases = json.loads((root / 'olderPrintings.json').read_text())
by_code = {**aliases, **{code: key for key, code in codes.items()}}
packs = {}
with tarfile.open(root.parents[1] / 'library/raw/netrunner-cards-json-dd06164a.tar.gz') as archive:
    for entry in archive:
        m = re.fullmatch(r'[^/]+/translations/([^/]+)/pack/.+\.json', entry.name)
        if not m:
            continue
        locale = m[1].replace('zh-hans', 'zh-Hans').replace('zh-hant', 'zh-Hant')
        rows = packs.setdefault(locale, {})
        for row in json.load(archive.extractfile(entry)):
            card_id = by_code.get(row['code'])
            if card_id not in codes:
                continue
            code = codes[card_id]
            for field in ('title', 'text'):
                key = f'print/{code}/{field}'
                if row.get(field) and (row['code'] == code or key not in rows):
                    value = row[field].replace('<li>', '\n• ')
                    rows[key] = re.sub(r'<[^>]*>|\{/?i\}', '', value).strip()
# F2PDrafer's community catalog also covers FFG. Pin the reviewed snapshot
# and require it when regenerating, so a refresh cannot drop modern names.
source = Path(sys.argv[1]).read_bytes()
if hashlib.sha256(source).hexdigest() != 'd04fb89219aaf14046074f62be92ca3e609c9529f90b2d43abe24f70ae810da2':
    raise ValueError('Expected the 2026-12-14 nrdb-zh-cards.json')
modern = {r['code']: r for r in json.loads(source)['cards']}
zh = packs['zh-Hans']
for card in cards:
    code = card['code']
    row = modern[code]
    for src, field in [('name_zh','title'), ('text_zh','text')]:
        if not row[src]:
            continue
        value = re.sub(r'<[^>]*>', '', row[src].replace('<li>', '\n• ')).strip()
        key = f'print/{code}/{field}'
        if field == 'title' and zh.get(key) and zh[key] != value:
            zh[f'print/{code}/alias'] = zh[key]
        zh[key] = value.replace('脑部伤害', '核心伤害')
hant = json.loads(subprocess.check_output(['uconv', '-x', 'Simplified-Traditional'],
    input=json.dumps(packs['zh-Hans'], ensure_ascii=False).encode()))
terms = {'操控器': '操作器', '存儲棧': '儲存棧', '網域傷害': '網路傷害', '中轉': '中繼',
         '計分區域': '計分區', '控制台': '控制平台', '特性卡': '身分卡', '程序': '程式',
         '子進程式': '子進程', '硬件': '硬體', '軟件': '軟體', '信息': '資訊'}
for key, value in hant.items():
    for before, after in terms.items():
        value = value.replace(before, after)
    hant[key] = value
packs['zh-Hant'] = {**hant, **packs.get('zh-Hant', {})}
for file in sorted((root / 'languages').glob('*.json')):
    rows = json.loads(file.read_text())
    rows = {k: v for k, v in rows.items() if not k.startswith('print/')}
    rows.update({k: v for k, v in sorted(packs.get(file.stem, {}).items()) if v})
    file.write_text(json.dumps(rows, indent=2, ensure_ascii=False) + '\n')
