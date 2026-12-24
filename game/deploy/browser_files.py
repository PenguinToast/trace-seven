"""Generated browser files that a pinned game may load after startup."""

LANGUAGES = ("ca", "de", "es", "fr", "it", "ja", "ko", "pl", "pt", "ru", "zh-Hans", "zh-Hant")
MODULES = ("pages", "ai", "importReplay")
PACKS = tuple(
    f"{kind}-{language}"
    for kind in ("art", "locale", "historical", "rules", "rulings")
    for language in (LANGUAGES if kind in ("art", "locale") else ("en", *LANGUAGES))
)
LAZY_LIMITS = {f"packs/{key}.{ext}": 8 * 1024**2
               for names, ext in ((MODULES, "js"), (PACKS, "json")) for key in names}
