# Expert Python — environments, packaging, testing, shipping

## Environments & dependencies
- One virtual environment per project: `python -m venv .venv` then activate
  (`.venv\Scripts\activate` on Windows). Never install into the system Python.
- Pin dependencies: `pip freeze > requirements.txt`, or better, keep a hand-written
  `requirements.txt`/`pyproject.toml` with ranges and a locked set. Install reproducibly with
  `pip install -r requirements.txt` (add `--require-hashes` for integrity).
- Vet a package before adding it (downloads, maintainer, recent activity, not a typosquat).
- `pyproject.toml` is the modern project/config home (build system, deps, tool config for
  black/ruff/mypy/pytest). Prefer it over scattered setup.py/setup.cfg.

## Quality tooling
- **ruff** — fast linter + formatter (replaces flake8/isort, and black for formatting).
- **black** — formatter if not using ruff format. **mypy**/**pyright** — static type checking.
- **pytest** — tests: plain `assert`, fixtures, `@pytest.mark.parametrize`, `monkeypatch`,
  `tmp_path`, `pytest.raises`. Aim for fast, isolated unit tests + a few integration tests.
- Run them: `ruff check .`, `mypy .`, `pytest -q`. Wire into CI.

## Debugging
- `python -X dev` and `-W error` surface warnings. `breakpoint()` drops into pdb;
  `python -m pdb script.py` to step. `faulthandler` for segfaults in C extensions.
- Read the full traceback bottom-up (the last line is the exception, the frames above are the
  call path). `traceback.print_exc()` in except blocks while debugging.
- Introspect at runtime instead of guessing an API: `dir(obj)`, `help(obj)`, `inspect.signature`,
  `type(x)`, `vars(x)`. Write such probes to a file and run them (not multi-line `python -c`).

## Packaging a Windows app
- **PyInstaller**: `pip install pyinstaller`; `pyinstaller --onefile --name MyApp app.py`
  (add `--noconsole` for a GUI). Output in `dist/`. Common issues: hidden imports
  (`--hidden-import`), missing data files (`--add-data "src;dest"`), and antivirus/Smart App
  Control flagging the unsigned exe (expected — keep SAC on; sign the binary to avoid blocks).
- Test the built exe on a clean path, not just from the source tree.

## Libraries worth knowing here
- Crypto/wallets (keyless, local): `cryptography`, `coincurve`/`ecdsa` (secp256k1),
  `bip-utils`/`mnemonic` (BIP-39/32/44), `bitcoinlib`, `eth-account`/`web3`. Keep keys off disk
  and out of logs; generate with `secrets`/`os.urandom`, never `random`.
- Data: `numpy`, `pandas`, `polars` (fast), `requests`/`httpx` (HTTP; httpx does async),
  `pydantic` (validation), `rich` (nice CLI output), `click`/`argparse` (CLIs).
- Follow the house rule: prefer local/keyless over anything needing an API key.

## Finish discipline
Create the venv + requirements, run ruff/mypy/pytest, RUN the program once and fix every error,
leave a README with setup/run steps, and remove scratch files. A script that errors isn't done.
