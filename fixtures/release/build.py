#!/usr/bin/env python3
"""Writes a copy of the fixture vault that mif-release can release.

    python3 fixtures/release/build.py <folder>

A release needs two things that the documents in `fixtures/corpus` do not have:
a notation for each record (`entity_id`), which is made from the file's name,
and a commit to be built from, so the copy is a Git repository with one commit.
Everything else is the same. `fixtures/corpus` itself is not changed, because
the gold set and the baselines are tied to its text.
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CORPUS = HERE.parent / "corpus"
# The commit has the same date each time, so a release of it has too.
DATE = "2026-07-01T09:00:00Z"


def with_notation(text: str, notation: str, path: Path) -> str:
    """The document with `entity_id` as the first field of its entity block."""
    before, block, after = text.partition("\nentity:\n")
    if not block or "\nentity:\n" in after:
        raise SystemExit(f"{path} does not have one entity block")
    return f'{before}{block}  entity_id: "{notation}"\n{after}'


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    target = Path(sys.argv[1])
    if target.exists():
        raise SystemExit(f"{target} is already there")
    shutil.copytree(CORPUS, target)
    shutil.copy(HERE / "profile.yaml", target / "release-profile.yaml")
    for path in sorted(target.rglob("*.md")):
        # The bytes matter: some documents hold invisible characters.
        text = path.read_bytes().decode("utf-8")
        path.write_bytes(with_notation(text, path.stem, path).encode("utf-8"))

    # Nothing of this machine's Git configuration is used, signing included.
    environment = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    environment |= {
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_AUTHOR_NAME": "Fixture",
        "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
        "GIT_AUTHOR_DATE": DATE,
        "GIT_COMMITTER_NAME": "Fixture",
        "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
        "GIT_COMMITTER_DATE": DATE,
    }
    for command in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-q", "-m", "The fixture vault"]):
        subprocess.run(["git", *command], cwd=target, env=environment, check=True)


if __name__ == "__main__":
    main()
