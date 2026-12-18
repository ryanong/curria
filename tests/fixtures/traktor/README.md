# Traktor fixture

`collection.nml` is hand-written in the shape Traktor Pro 3 writes (`NML VERSION="19"`),
with made-up tracks under `/Users/dj/Music`. Tests rewrite that directory to a temporary
one holding empty `a.mp3`, `b.mp3` and `Ambient/c.flac`; `missing.mp3` is never created and
the `beatport:` entry is a streaming track.

It holds a top-level playlist, a folder `Sets` with a playlist, a smart list and Traktor's
own `_RECORDINGS` list.
