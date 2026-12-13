# Trainer Training Points

The GM awards a trainer’s pool; the owner decides which Pokémon receive the points. An accepted transfer is one-way and one-for-one: 10 points leave the trainer and 10 reach the Pokémon. No automatic disobedience reduction applies to distribution. Specific earning formulas remain manual.

## Using the workflow

1. The appointed GM awards a trainer's pool: in **Room → Campaign rewards** (an active trainer, a positive amount and a reason), with **Adjust a character** (awards and corrections, Pokémon included), or in **Training encounters** alongside capture confirmation.
2. In **Library → Training Point pool**, with the campaign open, choose one of that trainer's Pokémon, an amount and a reason. **Review distribution** shows both balances; **Confirm distribution** sends it to the server, which applies it at once. No further GM approval is needed. Offline the pool is read-only.
3. Spend the Pokémon's balance through the progression workflow.

Both sheets must be reviewed, active, owned by the same player, connected by the trainer link and use the campaign's rules profile. Transfer amounts are whole numbers from 1–100,000; balances are bounded by the one-million-point limit. Characters in an active battle are locked until it ends.

## Authority

The server calculates and validates both balances (`Action::TransferPoints`). A transfer carries a stable operation ID, both expected revisions and the catalog fingerprint. Both sheets, their histories and the command's receipt are saved in one transaction. Retrying the same command returns its result without applying it again; reusing an operation ID is refused. Transfers cannot be reversed by a player; the GM corrects balances with **Adjust a character**, recorded with a reason.

Characters brought into a campaign before batch 4 may still carry local transfers made offline. Bringing their last local changes (**Characters on this computer → Finish moving**) replays the paired debit and credit and the purchases depending on them against the campaign's sheets, and rejects missing partners, forged balances, changed prerequisites and competing branches. That path goes away at the batch 6 cutover.

## Compatibility and preserved data

Point transfers run on the server since protocol 111 (batch 4c). Trainers use the versioned Training Point field, initially zero. Legacy trainer XP is unchanged and never becomes pool credit. Existing Pokémon points, historical awards, encounters, ownership and IDs remain unchanged. Each transfer appears in both characters' history (History page). Award formulas, automatic earning sessions and player refunds remain outside this feature.

## Validation

Since batch 4c: server tests cover transfers and every refusal (ownership, another player's Pokémon, unknown characters, balances, stale revisions, reused operation IDs, the battle lock), a retried transfer applied once, both sides stored together across a restart, history recorded per character, and a transfer over a real connection.

At 0.9.0 (historical, local pool):

- Rust regression suite (106 passed): trainer awards, 100 → 40 + 30 + 30 allocation, resource preservation, invalid amounts/ownership/trainer links, stale revisions/catalogs, transaction rollback, idempotency, restart and SQLite backup preservation.
- Coupled replay: allocations before transfers, purchases after/between transfers, orphaned credits/debits, forged balances, conflicting branches, explicit full-branch resolution and repeated imports.
- Real loopback host/separate GM integration: encounter award, capture, reconnect, offline transfer/purchase, host synchronization and repeated import. Host authority remains separate from GM authority.
- 16 frontend tests, 6 catalog/browser-preview checks, TypeScript, production build and Rust diagnostics passed.
- Windows portable startup passed in two isolated profiles; all four databases passed integrity checks and retained schema 4. Full interactive native acceptance and installer installation/upgrade/uninstall remain unverified; they are tracked in [remaining work](REMAINING-WORK.md).
