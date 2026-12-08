# Expert Python — language mastery

Write Python like a senior engineer: correct, idiomatic, fast enough, and typed. Target 3.11+.

## Idioms that matter
- Prefer comprehensions and generator expressions over manual loops when building collections;
  use a generator (`(...)`, `yield`) for large/streaming data to avoid holding it all in memory.
- Unpacking: `a, *rest = seq`; `for k, v in d.items()`; `enumerate`, `zip`, `itertools`.
- `with` for anything that must be closed (files, sockets, locks) — context managers guarantee
  cleanup; write your own with `contextlib.contextmanager` or `__enter__/__exit__`.
- EAFP over LBYL ("easier to ask forgiveness than permission" vs "look before you leap"):
  `try/except` around the operation rather than pre-checking, when the happy path is common.
- f-strings for formatting (`f"{x:.2f}"`, `f"{x=}"` for debug). Never build SQL/shell by string
  concatenation — use parameterized queries / `shlex`/arg lists.
- Use `pathlib.Path` over `os.path`; `dataclasses` (or `attrs`/`pydantic`) over ad-hoc dict blobs;
  `enum.Enum` for fixed sets.

## The data model (what makes code "Pythonic")
- Dunder methods define behavior: `__repr__` (always add a useful one), `__eq__`/`__hash__`,
  `__iter__`, `__len__`, `__getitem__`, `__call__`, comparison via `functools.total_ordering`.
- Default args are evaluated ONCE — never use a mutable default (`def f(x=[])` is a classic bug);
  use `None` and create inside.
- Closures capture variables by reference — the late-binding loop bug (`lambda: i` in a loop)
  needs `lambda i=i:`. Mutable default and late binding are the two most common silent bugs.
- Truthiness: empty containers, 0, "", None are falsy. Distinguish `is None` (identity) from `==`.

## Performance
- Profile before optimizing: `cProfile`, `timeit`, `line_profiler`. Measure, don't guess.
- Big-O first, then constants. Use `set`/`dict` for membership (O(1)) not `list` (O(n)).
- Local variable lookups are faster than global/attribute; hoist attribute access out of hot loops.
- Vectorize numeric work with NumPy instead of Python loops; use `array`, `bytes`, `memoryview`
  for tight memory. `functools.lru_cache` for pure, repeat-called functions.
- `str.join(list)` not `+=` in a loop; build lists then join.

## Concurrency (know which to use)
- **CPU-bound** → `multiprocessing` / `concurrent.futures.ProcessPoolExecutor`. The GIL means
  threads do NOT speed up pure-Python CPU work.
- **I/O-bound, many connections** → `asyncio` (`async def`, `await`, `asyncio.gather`,
  `asyncio.to_thread` to call blocking code). Don't block the event loop with sync I/O or CPU work.
- **I/O-bound, simple** → `ThreadPoolExecutor` is fine and simpler than asyncio.
- Protect shared state with `threading.Lock`; prefer `queue.Queue` for producer/consumer.

## Typing & correctness
- Add type hints to public functions; run `mypy` or `pyright`. Use `list[int]`, `dict[str, X]`,
  `X | None`, `typing.Optional`/`Protocol`/`TypedDict`/`Literal` as needed.
- Raise specific exceptions; never bare `except:` (it swallows KeyboardInterrupt/SystemExit) —
  catch the narrowest type, and re-raise with `raise ... from e` to keep the chain.
- Make illegal states unrepresentable: validate inputs at the boundary (pydantic/dataclass
  `__post_init__`), then trust them inside.
