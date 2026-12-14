"""Build embedded-asset Marble Flip packages. Integration credits are in ASSETS.md."""

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import zipfile

if sys.version_info < (3, 11):
    sys.exit("Marble Flip needs Python 3.11+. Set PYTHON to the interpreter path.")
import tomllib


ARM = "aarch64-unknown-linux-gnu"
WEB = "wasm32-unknown-emscripten"
BINARY = "marble-flip"
DIST = Path("dist")


def cargo_metadata(target):
    features = ["--features", "gizlet-os"] if target == ARM else []
    return json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version=1", "--filter-platform", target, *features,
    ]))


def crate_path(metadata, name):
    crate, = (item for item in metadata["packages"] if item["name"] == name)
    return Path(crate["manifest_path"]).parent


def check_arm(path):
    binary = path.read_bytes()
    if binary[:6] != b"\x7fELF\x02\x01" or binary[18:20] != b"\xb7\x00":
        sys.exit(f"{path} must be a little-endian ARM64 ELF file")
    if b"libraylib.so.600\0" not in binary:
        sys.exit(f"{path} must use the Gizlet OS Runtime 1 raylib 6.0 ABI (libraylib.so.600)")


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256")


def build_arm(app, release):
    check_arm(Path(os.environ["GIZLET_RAYLIB_LIB"]) / "libraylib.so")
    subprocess.run([
        "cargo", "build", "--release", "--locked", "--target", ARM, "--features", "gizlet-os",
        "--bin", BINARY,
    ], check=True)
    check_arm(release / BINARY)
    (app / "bin").mkdir()
    shutil.copy(release / BINARY, app / "bin" / BINARY)


def build_web(app, release, sdk):
    bridge = sdk / "emscripten.js"
    # All game data lives in the executable. A bridge change must still invalidate the link.
    fingerprint = digest(bridge).hexdigest()
    linker = [
        "--js-library", str(bridge), "-sUSE_GLFW=3", "-sGL_ENABLE_GET_PROC_ADDRESS=1",
        "-sALLOW_MEMORY_GROWTH=1", "-sSTACK_SIZE=4194304", "-sEXPORTED_RUNTIME_METHODS=GLFW",
    ]
    subprocess.run([
        "cargo", "rustc", "--release", "--locked", "--target", WEB, "--bin", BINARY, "--",
        f"-Cmetadata={fingerprint}", *[f"-Clink-arg={flag}" for flag in linker],
    ], check=True)
    script = release / f"{BINARY}.js"
    source = script.read_text(encoding="utf-8")
    wasm = re.search(r"""["']([\w.-]+\.wasm)["']""", source)
    if not wasm:
        sys.exit(f"Could not locate the WebAssembly module referenced by {script}")
    module = release / wasm[1]
    if not module.is_file():
        module = release / "deps" / wasm[1]
    with module.open("rb") as binary:
        if binary.read(4) != b"\0asm":
            sys.exit(f"{module} is not a WebAssembly module")
    shutil.copyfile(module, app / module.name)
    shutil.copyfile(script, app / script.name)
    for name in ("index.html", "handheld.css", "handheld.js"):
        shutil.copyfile(Path("web") / name, app / name)


def notices(app, metadata, target):
    for name in ("LICENSE", "ASSETS.md", "README.md"):
        shutil.copyfile(name, app / name)
    destination = app / "licenses"
    shutil.copytree("licenses", destination, ignore=shutil.ignore_patterns(".DS_Store"))
    shutil.copyfile(crate_path(metadata, "gizlet-device-input") / "LICENSE", destination / "device-input-LICENSE")
    shutil.copyfile(crate_path(metadata, "raylib-sys") / "raylib/LICENSE", destination / "raylib-LICENSE")
    # Include the notices for the embedded font when they live next to the source asset.
    for path in sorted(Path("assets").rglob("*")):
        if path.is_file() and path.suffix.lower() in {".txt", ".md"}:
            notice = destination / path
            notice.parent.mkdir(exist_ok=True, parents=True)
            shutil.copyfile(path, notice)
    if target == WEB:
        sdk = Path(os.environ["EMSDK"]) / "upstream/emscripten"
        shutil.copyfile(sdk / "LICENSE", destination / "emscripten.txt")
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    pending = [metadata["resolve"]["root"]]
    runtime = set()
    while pending:
        current = pending.pop()
        if current in runtime:
            continue
        runtime.add(current)
        for dependency in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
                pending.append(dependency["pkg"])
    for crate in metadata["packages"]:
        if crate["id"] in runtime and crate["source"] and crate["name"] != "gizlet-device-input":
            for license_file in Path(crate["manifest_path"]).parent.glob("LICENSE*"):
                if license_file.is_file():
                    shutil.copyfile(license_file, destination / f"{crate['name']}-{license_file.name}.txt")


def package(app, spec, target):
    item, = (entry for entry in spec["packages"] if entry["target"] == target)
    expected = ("lite", f"bin/{BINARY}") if target == ARM else ("full", "index.html")
    if (item["tier"], item["entry"]) != expected or not (app / item["entry"]).is_file():
        sys.exit(f"Check the tier and entry for {target} in gizlet.toml")
    manifest = {"schema": 3, "kind": spec.get("kind", "app"), "runtime": spec.get("runtime", 1)}
    for field in ("id", "version", "name", "names", "description", "descriptions", "category",
                  "color", "platform", "background"):
        if field in spec:
            manifest[field] = spec[field]
    manifest.update(item)
    if "icon" in spec:
        icon = Path(spec["icon"])
        manifest["icon"] = "icon" + icon.suffix.lower()
        shutil.copyfile(icon, app / manifest["icon"])
    (app / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n",
    )
    paths = sorted(path for path in app.rglob("*") if path.is_file())
    checksums = app / "CHECKSUMS"
    checksums.write_text("".join(
        f"{digest(path).hexdigest()}  {path.relative_to(app).as_posix()}\n" for path in paths
    ), encoding="utf-8", newline="\n")
    filename = "{id}-{version}-{target}-{tier}.gzl".format(**manifest)
    if Path(filename).name != filename:
        sys.exit("Invalid package name in gizlet.toml")
    output = app.parent / filename
    with zipfile.ZipFile(output, "w", allowZip64=False) as archive:
        for path in [*paths, checksums]:
            info = zipfile.ZipInfo(path.relative_to(app).as_posix())
            info.create_system = 3
            info.external_attr = (0o100755 if info.filename == f"bin/{BINARY}" else 0o100644) << 16
            archive.writestr(info, path.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
    print(output.replace(DIST / filename))


def main():
    args = sys.argv[1:]
    if args not in (["arm"], ["web"], ["web", "--package"], ["sdk"]):
        sys.exit("Usage: scripts/pack.py arm | web [--package] | sdk")
    target = ARM if args == ["arm"] else WEB
    metadata = cargo_metadata(target)
    sdk = crate_path(metadata, "gizlet-device-input") / "web/src"
    if args == ["sdk"]:
        print(sdk)
        return
    spec = tomllib.loads(Path("gizlet.toml").read_text(encoding="utf-8"))
    os.environ["GIZLET_APP_VERSION"] = spec["version"]
    release = Path(metadata["target_directory"]) / target / "release"
    DIST.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=DIST) as stage:
        app = Path(stage) / "game"
        app.mkdir()
        if target == ARM:
            build_arm(app, release)
        else:
            build_web(app, release, sdk)
        notices(app, metadata, target)
        if args != ["web"]:
            package(app, spec, target)
        if target == WEB:
            destination = DIST / "web"
            if destination.exists():
                destination.rename(Path(stage) / "previous")
            app.rename(destination)
            print(destination / "index.html")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
    except (OSError, ValueError) as error:
        sys.exit(f"Could not build Marble Flip: {error}")
