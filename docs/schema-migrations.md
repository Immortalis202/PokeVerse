# Database schema upgrades

PokeVerse currently opens library schema 4 and campaigns schema 6. Other library and campaigns versions are refused; keep the original files and use a compatible build. Historical campaigns versions 4 and 5 require JSON-to-table transformations and are not supported by this upgrade path. Keep a separate copy of the complete data directory; use a historically compatible build to open and upgrade that copy, and verify its data before attempting to open it here. If no compatible build and upgrade path can be verified, leave the original untouched and do not attempt a manual version change. The historical conversion rewrites campaign JSON, so a conversion using the current model could discard fields it no longer recognizes.

The server accepts account schema 2 and 3 only when paired with a supported library schema 4 and campaigns schema 6. Some historical server installations may have older library layouts and will be refused even if their account schema is 2. Version 2 gains tabletop and asset tables; early version 3 databases gain the asset table that was added without a version increment. The server validates known table definitions before upgrading, creates a SQLite snapshot named `campaigns.db.pre-server-v<version>-<id>.db` beside the database, and applies changes in a transaction. Preserve this snapshot for rollback and keep matching library and campaign databases together. Unknown, malformed and newer server versions are rejected.

An existing server directory must contain both databases and its original identity. If either is missing, restore a matching backup rather than creating replacements.

Earlier campaigns schema 6 databases may lack `trainer_images`. When their other campaign tables match the known schema, opening them creates a SQLite snapshot before adding the table.

Same-server restore validates and upgrades a pre-portrait campaign database; if the conversion fails, the pre-restore database snapshot is restored.

Same-server restore validates supported server schemas 2 and 3 before copying. The server schema upgrade and restore audit entry run within rollback protection: if either fails, both live databases are restored from the pre-restore snapshot.
