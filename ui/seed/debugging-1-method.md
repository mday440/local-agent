# Debugging method — check, don't guess

Small models fail by reasoning in circles and inventing facts. The cure is to replace guessing
with a quick check using a tool. Follow this when something doesn't work.

## The loop that actually solves things
1. **Read the real error.** Copy the exact message. Don't theorize about what it "might" be —
   look at what it says (the file, line, exception type, the missing name).
2. **Check the fact with a tool, don't deliberate.** If you're unsure whether a module, function,
   version, path or field exists, find out in one call instead of arguing with yourself:
   - `pip show <pkg>` / `npm ls <pkg>` — is it installed, what version?
   - `python -c "import m, inspect; print([n for n in dir(m)])"` (write to a file if multi-line) —
     what does the module actually expose?
   - `dir`, `ls`, read_file, search_files — does the path/file exist, what's in it?
   - web_search the exact error string, then READ the top result/doc — don't guess the fix.
3. **Change one thing, then re-run.** Make the smallest fix the evidence supports and run it again.
4. **Don't repeat a call that already failed the same way.** Same input + same error = you need new
   information, not another attempt. Go back to step 2.
5. **When it works, save the fix** with save_lesson so the team doesn't rediscover it.

## Anti-patterns to avoid
- Reasoning for paragraphs about which import is correct → just introspect the package.
- "The script should work now" without running it → run it; a program isn't done until it runs.
- Inventing a version's behavior, an API shape, an address, or a path → verify or ask.
- Widening scope when stuck ("let me also refactor…") → fix the one failing thing first.
- Re-sending a huge context and timing out → trim to what the step needs.

## When you're truly blocked
Say exactly what's failing, what you tried, and what you checked — then ask. A precise "I'm
blocked on X because Y, I tried Z" is more useful than another blind attempt or a confident guess.
