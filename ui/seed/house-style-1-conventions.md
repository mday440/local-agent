# Shiba10G house style — how we build here

Standing conventions for every project on this machine. Follow them unless the user says
otherwise for a specific task.

## Core rules
- **Keyless and offline-first.** Do NOT sign up for, request, pay for, or use any third-party
  API key, and do not create accounts. Prefer tools and data sources that need no key. If
  something seems to require an external API, stop and tell the user instead of hunting for one.
- **No external calls when a local option exists.** Prefer a local node, local file, or bundled
  tool over a remote service. When a remote read is unavoidable (e.g. a public block explorer),
  use a keyless endpoint, add timeouts + backoff, and never hammer it.
- **Keep Smart App Control ON.** The user keeps Windows Smart App Control enabled; unsigned
  self-built apps may be blocked — that's expected. Never advise disabling it. Deliver through
  the normal installer flow or note that signing is needed.
- **The user's own systems only.** Build defensively; never build tooling to attack systems or
  move funds the user doesn't own. Wallet work is for the user's own wallets.

## Build conventions
- **Target hardware:** Windows PC, Intel Arc B570 (10 GB). Size models/context to fit 10 GB VRAM.
- **Thick clients:** most projects are desktop apps (Tauri preferred for new ones, Electron where
  already chosen). Ship a Windows installer.
- **Exact values:** use the identifiers the user gives (paths, addresses, keys, URLs) verbatim.
  Never invent, guess, or use a placeholder/example value. If one is missing, ask.
- **Build where told:** if a task names a drive/folder (e.g. "on D:"), create the deliverable
  there with full absolute paths, and tell teammates the exact path.
- **Finish clean:** a program isn't done until it runs without errors. Leave a short README and
  delete scratch/test files so the user is left with a tidy, working result.
- **Reproducible:** pin dependencies (requirements.txt / package-lock.json / Cargo.lock) and
  vet new ones before adding them.

## Naming & brand
- The user's software brand is Averion; the agent app is Shiba10G. Keep names the user sets.
- Don't publicly name the user's employer beyond what they've allowed.

This file is a good candidate to also paste (shortened) into Agents → Team memory, so these
rules are injected into every agent on every task, not just when knowledge is searched.
