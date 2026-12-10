# Compendium item sprites

Item artwork is bundled locally in `public/compendium/items` for offline use.
`apps/desktop/src/item-sprites.json` records the exact Bulbagarden Archives file page and
original dimensions for each matched catalog name. `coverage.json` in the asset
directory records unmatched names, which display the category's backpack icon.

The requested reference is [Abomasite on Bulbapedia](https://bulbapedia.bulbagarden.net/wiki/Abomasite)
and its [Champions bag sprite](https://archives.bulbagarden.net/wiki/File:Bag_Abomasite_Champs_Sprite.png).
Pokémon game artwork belongs to its respective owners, including Nintendo,
Creatures, and GAME FREAK; hosting by Bulbagarden does not grant ownership of
the underlying game artwork. See the [Bulbagarden Archives copyright policy](https://archives.bulbagarden.net/wiki/Archives:Copyrights).

Reproduce the import from the app directory with
`python scripts/import-item-sprites.py`. The importer checks item pages for exact
bag-sprite names, preferring Champions, Scarlet/Violet, and then the standard
bag sprite. Only explicit spelling aliases are used; custom supplies are not
assigned approximate artwork. Only decorative assets are imported; Pokerole
item rules and descriptions remain sourced from the existing catalog.
