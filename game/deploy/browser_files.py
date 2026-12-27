"""Generated browser files and exact pin names shared by release checks."""

LANGUAGES = ("ca", "de", "es", "fr", "it", "ja", "ko", "pl", "pt", "ru", "zh-Hans", "zh-Hant")
MODULES = ("pages", "ai", "importReplay")
PACKS = tuple(
    f"{kind}-{language}"
    for kind in ("art", "locale", "historical", "rules", "rulings")
    for language in (LANGUAGES if kind in ("art", "locale") else ("en", *LANGUAGES))
)
LAZY_LIMITS = {f"packs/{key}.{ext}": 8 * 1024**2
               for names, ext in ((MODULES, "js"), (PACKS, "json")) for key in names}
# Release notes are addressed directly by digest. They use no CDN alias
# and their independent pins live in manifest.json, outside the game shell.
NOTES = {language: f"packs/notes-{language}.json" for language in LANGUAGES}
PACK_LIMITS = {**LAZY_LIMITS, **dict.fromkeys(NOTES.values(), 8 * 1024**2)}
HTML_PINS = {**{f"pack-{key}": f"packs/{key}.json" for key in PACKS},
             **{f"module-{key}": f"packs/{key}.js" for key in MODULES}}
