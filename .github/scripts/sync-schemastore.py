import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import urljoin, urlsplit
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[2]
SCHEMAS = ROOT / "www.schemastore.org"
MANIFEST = Path(__file__).with_name("schemastore-upstream.json")
SCHEMA_NAMES = {"cargo.json", "pyproject.json"}
SHA = re.compile(r"[0-9a-f]{40}")
REF = re.compile(r'("\$ref"\s*:\s*)("(?:\\.|[^"\\])*")')


def parse_json(source):
    def unique_object(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError(f"duplicate JSON key: {key}")
            result[key] = value
        return result

    def reject_constant(value):
        raise ValueError(f"invalid JSON constant: {value}")

    return json.loads(
        source, object_pairs_hook=unique_object, parse_constant=reject_constant
    )


def download(url):
    headers = {"User-Agent": "tombi-schemastore-sync"}
    if url.startswith("https://api.github.com/"):
        headers["Accept"] = "application/vnd.github+json"
        if token := os.environ.get("GH_TOKEN"):
            headers["Authorization"] = f"Bearer {token}"
    with urlopen(Request(url, headers=headers), timeout=60) as response:
        return response.read().decode("utf-8")


def normalize_refs(source, name):
    def check_resource_ids(value, root=False):
        if isinstance(value, dict):
            if not root and "$id" in value:
                raise ValueError(
                    "nested schema $id requires manual reference resolution"
                )
            for child in value.values():
                check_resource_ids(child)
        elif isinstance(value, list):
            for child in value:
                check_resource_ids(child)

    check_resource_ids(parse_json(source), root=True)

    def replace(match):
        ref = json.loads(match[2])
        if not ref or ref.startswith("#") or urlsplit(ref).scheme:
            return match[0]
        # Embedded tombi:// IDs cannot resolve relative references to unbundled schemas.
        return match[1] + json.dumps(
            urljoin(f"https://www.schemastore.org/{name}", ref)
        )

    return REF.sub(replace, source)


def customizations(value, path=()):
    result = {}
    if isinstance(value, dict):
        for key, child in value.items():
            if key.startswith("x-tombi-") or (not path and key == "$id"):
                result[path + (key,)] = child
            else:
                result.update(customizations(child, path + (key,)))
    elif isinstance(value, list):
        for index, child in enumerate(value):
            result.update(customizations(child, path + (index,)))
    return result


def main():
    revisions = parse_json(MANIFEST.read_text())
    if set(revisions) != SCHEMA_NAMES or any(
        not isinstance(sha, str) or not SHA.fullmatch(sha) for sha in revisions.values()
    ):
        raise ValueError(
            f"{MANIFEST.name} must pin cargo.json and pyproject.json to commit SHAs"
        )

    updates = {}
    for name, base_sha in revisions.items():
        try:
            commits = json.loads(
                download(
                    "https://api.github.com/repos/SchemaStore/schemastore/commits"
                    f"?sha=master&path=src/schemas/json/{name}&per_page=1"
                )
            )
            latest_sha = commits[0]["sha"]
            if not SHA.fullmatch(latest_sha):
                raise ValueError("GitHub returned an invalid commit SHA")
            if latest_sha == base_sha:
                print(f"{name}: already up to date ({base_sha})")
                continue

            print(f"{name}: applying {base_sha} -> {latest_sha}", flush=True)
            sources = []
            for sha in (base_sha, latest_sha):
                source = download(
                    f"https://raw.githubusercontent.com/SchemaStore/schemastore/{sha}"
                    f"/src/schemas/json/{name}"
                )
                sources.append(normalize_refs(source, name))
            if sources[0] == sources[1]:
                print(f"{name}: no net upstream changes ({latest_sha})")
                continue

            local = SCHEMAS / name
            local_customizations = customizations(parse_json(local.read_text()))
            with tempfile.TemporaryDirectory() as directory:
                base, upstream = (
                    Path(directory) / part for part in ("base", "upstream")
                )
                base.write_text(sources[0])
                upstream.write_text(sources[1])
                merged = subprocess.run(
                    ["git", "merge-file", "-p", str(local), str(base), str(upstream)],
                    capture_output=True,
                    text=True,
                    check=False,
                )
            if merged.returncode:
                raise ValueError(
                    f"upstream overlaps local changes; merge manually and update {MANIFEST.name}"
                )
            merged_customizations = customizations(parse_json(merged.stdout))
            if any(
                merged_customizations.get(path) != value
                for path, value in local_customizations.items()
            ):
                raise ValueError(
                    "merge would change Tombi customizations; integrate manually"
                )
            updates[name] = merged.stdout
            revisions[name] = latest_sha
        except (OSError, ValueError, KeyError, IndexError, TypeError) as error:
            raise RuntimeError(
                f"{name}: {error}; no schema or revision files were written"
            ) from error

    for name, source in updates.items():
        (SCHEMAS / name).write_text(source)
    if updates:
        MANIFEST.write_text(json.dumps(revisions, indent=2) + "\n")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError) as error:
        sys.exit(f"SchemaStore sync failed: {error}")
