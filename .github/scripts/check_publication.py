"""Replay the demo's migrate and seed commands against a fresh SQLite file."""

import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile


# Seed yajra/laravel-address c44c86a on SQLite with the Q1 2026 workbook.
# Run fingerprint() on each PHP table to reproduce these reference values.
REFERENCE = {
    "regions": (18, "e1f46f529b066d1176b71a00f80788a2c2645db3854691788c29e855b39d2e2b"),
    "provinces": (118, "58ff5fae0c731df301fb79a4a9df46324b19e98c6b550e89e50e38d4fda57718"),
    "cities": (1655, "3223aa22a52da7081e07f86c43dba2ecaf86cad3639d0ab589289437a7493204"),
    "barangays": (42010, "9b8d21c36c905b4cdf83099b51a269743a435d2752fdbffd91d78b897904a9d1"),
}


def fingerprint(connection, table):
    """Hash every field, including the numeric IDs and empty codes, in import order."""
    digest = hashlib.sha256()
    count = 0
    cursor = connection.cursor()
    cursor.row_factory = sqlite3.Row
    for row in cursor.execute(f"SELECT * FROM {table} ORDER BY id"):
        line = json.dumps(dict(row), sort_keys=True, ensure_ascii=False, separators=(",", ":"))
        digest.update((line + "\n").encode())
        count += 1
    return count, digest.hexdigest()


def verify(database):
    subprocess.run(
        ["cargo", "run", "--locked", "-p", "address-demo", "--", "migrate", "--seeder", "address"],
        env={**os.environ, "ADDRESS_DEMO_DATABASE_URL": f"sqlite:{database}?mode=rwc"},
        check=True,
    )
    connection = sqlite3.connect(f"file:{database}?mode=ro", uri=True)
    try:
        for table, expected in REFERENCE.items():
            actual = fingerprint(connection, table)
            if actual != expected:
                raise SystemExit(f"{table} differs from PHP. Expected {expected}, got {actual}.")
            print(f"Verified all {actual[0]} PHP rows in {table}.")
    finally:
        connection.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        verify(Path(directory) / "addresses.sqlite")
