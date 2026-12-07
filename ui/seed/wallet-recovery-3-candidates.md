# Wallet recovery — password & passphrase pattern modeling

## Scope (important)
This turns the OWNER'S OWN memory fragments into a bounded, structured search for THEIR OWN
wallet password or BIP-39 passphrase. It is constraint-solving from what the user remembers —
not blind guessing, not a dictionary attack on an unknown target, and never against a wallet
the user doesn't own. If the user can't supply real fragments of their own, recovery isn't
possible and you should say so rather than mass-brute-forcing (which is infeasible anyway).

## Turn memory into structure, not blind guesses
Interview the user for everything they remember, then model it instead of trying random words:
- **Base tokens**: words, names, pets, places, teams, bands, dates, numbers they'd have used.
- **Habits**: do they capitalize the first letter? append a year or `!`/`#`? use leetspeak
  (a→@, e→3, s→$)? separate words with `-`/`_`/`.`? reuse a base password with a site suffix?
- **Keyboard walks**: `qwerty`, `asdfgh`, `1qaz2wsx` — include if that's their style.
- **Length/charset**: shortest and longest it could be; whether symbols/digits were used.

## Express it as token lists + mask rules (BTCRecover style)
- **Token file**: list the remembered pieces; the tool tries combinations/orderings of them.
  Mark tokens optional (`+`), anchored to the start/end, or mutually exclusive as appropriate.
- **Typos/case/leet**: enable bounded typo rules (one or two substitutions), case toggling,
  and leet maps — but keep them bounded so the space stays searchable, not astronomical.
- **Masks**: when structure is known (e.g. "a word, then 4 digits, then a symbol"), a mask
  like `?l?l?l?l?d?d?d?d?s` expresses it far more efficiently than a wordlist.
- **Passphrase (25th word)**: model it the same way — it's usually a memorable phrase, date or
  word the user chose, so build candidates from their own themes.

## Keep the search sane
- Estimate the keyspace before running. If it's astronomically large, the model is too loose —
  go back to the user for a stronger constraint rather than launching a hopeless run.
- Order candidates by likelihood (their strongest memories first) so a hit comes early.
- Save what worked/didn't as a lesson so a later attempt doesn't repeat it.

Hand the token file / mask set to the offline tool workflow (next pack). Never run candidate
testing against a seed or keystore while the machine is online, and never send candidates,
seeds or keys anywhere off the machine.
