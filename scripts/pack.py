"""Writes manifest.json and CHECKSUMS into an assembled app folder and zips it into its .gzl.
Adapted from gizlet/overeaten (MIT)."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib
import zipfile

app = Path(sys.argv[1])
target = sys.argv[2]
spec = tomllib.loads(Path("gizlet.toml").read_text(encoding="utf-8"))
package, = (item for item in spec["packages"] if item["target"] == target)

manifest = {"schema": 1}
for key in ("id", "name", "version", "description", "runtime", "color"):
    manifest[key] = spec[key]
for key in ("names", "descriptions"):
    if key in spec:
        manifest[key] = spec[key]
for key in ("target", "tier", "entry"):
    manifest[key] = package[key]
manifest["icon"] = "icon.png"
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version=1", "--filter-platform", target,
]))
device_input = next(Path(pkg["manifest_path"]).parent for pkg in metadata["packages"] if pkg["name"] == "gizlet-device-input")
(app / "licenses").mkdir(exist_ok=True)
shutil.copyfile(device_input / "LICENSE", app / "licenses/gizlet-device-input-MIT.txt")
shutil.copyfile(spec["icon"], app / manifest["icon"])
(app / "manifest.json").write_text(
    json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n"
)

output = app.parent / "{id}-{version}-{target}-{tier}.gzl".format(**manifest)
checksum_path = app / "CHECKSUMS"
paths = sorted(path for path in app.rglob("*") if path.is_file() and path != checksum_path)
checksums = []
for path in paths:
    with path.open("rb") as source:
        digest = hashlib.file_digest(source, "sha256").hexdigest()
    checksums.append(f"{digest}  {path.relative_to(app).as_posix()}\n")
checksum_path.write_text("".join(checksums), encoding="utf-8", newline="\n")
with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED, allowZip64=False) as archive:
    for path in [*paths, checksum_path]:
        archive.write(path, path.relative_to(app).as_posix())
print(output)
