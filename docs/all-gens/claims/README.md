# Claims

One text file per person or branch, named after it: `gen67-abilities.txt`. One pattern per line; `*` matches anything:

```
# until 2026-12-26
ability:a*
condition:aurora*
1f2e3d4c
```

A pattern is an effect as `node tools/event-core/handlers.cjs --todo` prints it, or a handler's hash.
`--todo --free` hides everything claimed. A block claimed by two files is printed as a warning. Delete the file when done.
