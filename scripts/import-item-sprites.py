"""Import verified bag sprites from Bulbapedia/Bulbagarden Archives.

Run from the application directory. Custom tabletop items without an exact
video-game equivalent retain the category icon; no approximate art is assigned.
"""
import json
import pathlib
import re
import time
import unicodedata
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[1]
DESKTOP = ROOT / "apps" / "desktop"
OUT = DESKTOP / "public" / "compendium" / "items"
OUT.mkdir(parents=True, exist_ok=True)
HEADERS = {"User-Agent": "PokeVerse/1.0 (local compendium item sprite importer)"}
ALIASES = {
    "Greatball": "Great Ball", "Masterball": "Master Ball",
    "Ultraball": "Ultra Ball", "Pokeball": "Poké Ball",
    "Old Pokeball": "Poké Ball (Hisui)", "PokeDoll": "Poké Doll",
    "Pokedex": "Pokédex", "Pokémon Repel": "Repel",
    "Black Belt": "Black Belt (item)", "Metronome": "Metronome (item)",
}

def get(url):
    for attempt in range(3):
        try:
            return urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=40).read()
        except Exception:
            if attempt == 2:
                raise
            time.sleep(2)

def api(host, **params):
    return json.loads(get(f"https://{host}/w/api.php?" + urllib.parse.urlencode({
        "format": "json", "formatversion": 2, **params,
    })))

def normalized(name):
    return re.sub(r"[^a-z0-9]", "", unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode().lower())

items = [json.loads(p.read_text(encoding="utf-8-sig")) for p in sorted((ROOT.parent / "Pokerole-Data/v3.0/Items").glob("*.json"))]
cache_path = ROOT / "tmp" / "item-sprite-pages.json"
cache_path.parent.mkdir(parents=True, exist_ok=True)
pages = json.loads(cache_path.read_text(encoding="utf-8")) if cache_path.exists() else {}
for index, item in enumerate(items):
    name = item["Name"]
    if name in pages:
        continue
    title = ALIASES.get(name, name)
    images = []
    continuation = {}
    while True:
        result = api("bulbapedia.bulbagarden.net", action="query", titles=title, redirects=1, prop="images", imlimit="max", **continuation)
        for page in result.get("query", {}).get("pages", []):
            images.extend(image["title"] for image in page.get("images", []))
        if "continue" not in result:
            break
        continuation = result["continue"]
    pages[name] = images
    cache_path.write_text(json.dumps(pages, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Pages {index + 1}/{len(items)}: {name}", flush=True)

manifest = {}
manifest_path = DESKTOP / "src/item-sprites.json"
previous = json.loads(manifest_path.read_text(encoding="utf-8")) if manifest_path.exists() else {}
missing = []
for item in items:
    name = item["Name"]
    if name in previous and (DESKTOP / "public" / previous[name]["src"].lstrip("/")).exists():
        manifest[name] = previous[name]
        continue
    target = normalized(ALIASES.get(name, name).removesuffix(" (item)"))
    candidates = []
    for title in pages[name]:
        match = re.fullmatch(r"File:Bag (.+?) Sprite\.png", title)
        if not match:
            continue
        body = match[1]
        for suffix, priority in [(" Champs", 0), (" SV", 1), ("", 2), (" BDSP", 3), (" LA", 4), (" ZA", 5), (" held", 6)]:
            base = body[:-len(suffix)] if suffix and body.endswith(suffix) else body if not suffix else None
            if base is not None and normalized(base) == target:
                candidates.append((priority, title))
    if not candidates:
        missing.append(name)
        continue
    _, title = min(candidates)
    result = api("archives.bulbagarden.net", action="query", titles=title, prop="imageinfo", iiprop="url|size")
    info = next((p["imageinfo"][0] for p in result["query"]["pages"] if p.get("imageinfo")), None)
    if not info:
        missing.append(name)
        continue
    filename = re.sub(r"[^a-z0-9]+", "-", normalized(name)) + ".png"
    destination = OUT / filename
    if not destination.exists():
        data = get(info["url"])
        if not data.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError(f"Not a PNG: {name}")
        destination.write_bytes(data)
    manifest[name] = {"src": f"/compendium/items/{filename}", "source": info["descriptionurl"], "width": info["width"], "height": info["height"]}
    print(f"Sprite: {name}", flush=True)
manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
(OUT / "coverage.json").write_text(json.dumps({"matched": len(manifest), "total": len(items), "missing": missing}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print(f"Imported {len(manifest)}/{len(items)}; missing: {', '.join(missing)}", flush=True)
