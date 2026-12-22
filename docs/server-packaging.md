# Server packaging

`npm run build:server` builds the server and catalog, then updates the executable and `catalog.db` in `release/server`. Other files there, including `pokeverse-data`, are retained. The packaging step stages both inputs before replacing either output and attempts to restore previous files if an update fails. It refuses symbolic links and junctions in packaging paths. Do not modify the destination concurrently with packaging.

If rollback itself fails, the error identifies a `.server-package-*` directory containing recovery files. Stop packaging and restore those files manually before removing that directory. Back up your server data independently; packaging is not a backup.
