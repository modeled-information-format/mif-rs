# The proving vault

`corpus/` is an invented MIF vault of 398 documents: Skerrow Island Ferries,
its vessels, routes, teams, rules, and records. Nothing in it exists.

It has what the pinned `design-patterns-for-ai` vault lacks, so that temporal
retrieval can be measured.

| Property | In the vault |
| --- | --- |
| Facts that change | A route's vessel, a vessel's berth and maintainers, a system's supplier, a harbour's manager, a course's and a project's team: back-to-back periods in each edge's `metadata` |
| Dated versions | 16 policies in four versions and 12 procedures in three, joined by `supersedes` |
| Documents that expire | Yearly safety certificates, incident reports and notes with a `ttl`, every decay model |
| Documents not yet in force | Three policies that start in 2027, recorded in 2026 |
| Late and early records | Incidents recorded days after they happened; policies recorded before they apply |
| Doubtful documents | Eight low-trust notes that contradict the record |
| Paths | Up to three edges with one answer, some through facts that have changed |
| Scopes | `operations/`, `_shared/`, and `board/` |

## Changing it

Edit `build.py`, never the corpus, then:

```sh
python3 fixtures/proving/build.py
mif-retrieval eval generate --corpus fixtures/proving/corpus --name proving
```

The script uses only the Python standard library and writes the same bytes
each time. `just check` does not run it; it validates the committed corpus
(`crates/mif-retrieval-eval/tests/proving_corpus.rs`) and fails when the gold
set does not match it.
