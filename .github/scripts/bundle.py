"""Build and test the engine-only source ZIP. Requires Python 3.11+ and Rust."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[2]
# Keep the published package independent of papers, submission records, Git
# metadata, release artifacts and any other files present in the checkout.
FILES = (
    "Cargo.toml", "Cargo.lock", "LICENSE", "interface.json", "rustfmt.toml",
    "examples/diary.csv", "tests/frozen.rs", "tests/frozen.txt", "tests/replies.txt",
)


def inputs(version):
    package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]
    interface = json.loads((ROOT / "interface.json").read_text())
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version) or not (
        package["name"] == "bs-engine" and version == package["version"] == interface["version"]
    ):
        raise SystemExit("Use the numeric version in both Cargo.toml and interface.json as the tag.")
    paths = [ROOT / f for f in FILES]
    paths.extend(sorted((ROOT / "src").glob("*.rs")))
    files = {}
    source = hashlib.sha256()
    for path in paths:
        if path.is_symlink() or not path.is_file() or path.resolve() != path:
            raise SystemExit(f"Expected a regular source file at {path}")
        key = path.relative_to(ROOT).as_posix()
        files[key] = path.read_bytes()
        # The report identifies the implementation by the names and contents
        # of the Rust files in src/, in filename order.
        if path.parent == ROOT / "src":
            source.update(path.name.encode() + b"\0" + files[key])
    files["BUILD.txt"] = f"""bs-engine {version}

From this directory with Rust and Cargo installed, run

    cargo test --locked --offline
    cargo run --locked --offline --release -- --csv examples/diary.csv lifts

The example and test inputs are synthetic. For documentation see
https://github.com/eskorzon/bs-engine/tree/{version}
""".encode()
    return files, source.hexdigest()


def bundle(version, out):
    files, source = inputs(version)
    name = f"bs-engine-{version}"
    # ZIP_STORED and fixed metadata keep the bytes independent of the clock,
    # local file modes, tag commit, host OS and compression library.
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for key, content in sorted(files.items()):
            entry = zipfile.ZipInfo(f"{name}/{key}", date_time=(1980, 1, 1, 0, 0, 0))
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            z.writestr(entry, content)
    data = buf.getvalue()
    with tempfile.TemporaryDirectory() as tmp, zipfile.ZipFile(io.BytesIO(data)) as z:
        z.extractall(tmp)
        clean = Path(tmp) / name
        subprocess.run(["cargo", "test", "--locked", "--offline", "--target-dir", str(Path(tmp) / "target")],
                       cwd=clean, check=True)
    out.mkdir(parents=True, exist_ok=True)
    filename = f"{name}-source.zip"
    checksum = hashlib.sha256(data).hexdigest()
    (out / filename).write_bytes(data)
    (out / (filename + ".sha256")).write_text(f"{checksum}  {filename}\n", encoding="ascii", newline="\n")
    print(f"ZIP SHA-256     {checksum}  {filename}")
    print(f"Rust SHA-256    {source}  src/*.rs")
    return checksum, source


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="Release tag, e.g. 0.1.4")
    parser.add_argument("--out", type=Path, default=ROOT / "target/bundle")
    args = parser.parse_args()
    bundle(args.version, args.out)
