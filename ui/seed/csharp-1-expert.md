# Expert C# — language mastery

Write modern C# (12 / .NET 8+): clear, type-safe, async-correct, allocation-aware.

## Modern idioms
- `var` for obvious types; target-typed `new()` when the type is on the left.
- Records for immutable data: `record Point(int X, int Y);` — value equality + `with` expressions.
- Pattern matching: `switch` expressions, property/positional/relational patterns, `is` patterns
  (`if (obj is Foo { Count: > 0 } f)`). Prefer over long if/else chains.
- Nullable reference types ON (`<Nullable>enable</Nullable>`): use `?`, `!` (null-forgiving) only
  when you can prove non-null, and `??`/`?.`/`??=`. Treat warnings as errors where you can.
- Collection expressions `[1, 2, 3]`, spread `[.. a, .. b]`; LINQ for queries (`Where`, `Select`,
  `Any`, `First/FirstOrDefault`, `GroupBy`) — readable, but materialize with `ToList()` when you
  iterate multiple times or need to avoid repeated enumeration.
- `string` interpolation `$"{x:N2}"`; `StringBuilder` for loops; `Span<T>`/`ReadOnlySpan<char>`
  for hot, allocation-sensitive parsing.

## Types & memory
- `class` = reference type (heap, by reference); `struct` = value type (copied) — keep structs
  small and immutable (`readonly struct`). Know the difference; it drives correctness and GC.
- Dispose unmanaged/IO resources: `using var f = File.OpenRead(...)` or `await using` for
  `IAsyncDisposable`; implement `IDisposable` when you hold such resources.
- Prefer immutability and `readonly`; expose `IReadOnlyList<T>`/`IEnumerable<T>` over `List<T>`.

## Async done right
- `async`/`await` for I/O. Return `Task`/`Task<T>` (or `ValueTask` for hot paths); name methods
  `...Async`.
- NEVER `async void` (except event handlers) — it can't be awaited and swallows exceptions.
- Don't block on async (`.Result`/`.Wait()`) — it deadlocks in some contexts; await all the way up.
- Use `CancellationToken` and pass it through. `await Task.WhenAll(...)` for parallel I/O.
- CPU-bound work: `Task.Run` / `Parallel.For` / PLINQ — not the async machinery.

## Error handling & correctness
- Catch specific exceptions; don't swallow. Use `try/finally` or `using` for cleanup. Throw
  `ArgumentNullException.ThrowIfNull(x)`, `ArgumentException` for bad input at the boundary.
- Favor the compiler: nullable enabled, `required` members, `init`-only setters, enums over magic
  constants, and `sealed` classes by default unless designed for inheritance.
- Equality: override `Equals`/`GetHashCode` together (or use records). `==` vs `.Equals` for
  reference vs value semantics.
