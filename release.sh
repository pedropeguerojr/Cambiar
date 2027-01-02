#!/bin/bash
# Builds this version, signs it as an update, and adds it to the website. For the maintainer: it needs
# the website's folder and the private signing key, which are kept outside this project.
set -euo pipefail
cd "$(dirname "$0")"
site=${CAMBIAR_SITE:-../cambiar-site/site}
key=${CAMBIAR_KEY:-../cambiar-release-key/update.key}
[ -f "$key" ] || { echo "The key that signs updates is missing: $key"; exit 1; }
[ -d "$site" ] || { echo "The website isn't at $site"; exit 1; }
public=$(swift tools/sign.swift public "$key")
grep -q "\"$public\"" src/update.rs || { echo "The key doesn't match the one in src/update.rs, so Cambiar would refuse this update."; exit 1; }

cargo test --features mcp
./build.sh --zip
version=$(plutil -extract CFBundleShortVersionString raw build/Cambiar.app/Contents/Info.plist)
SITE="$site" VERSION="$version" KEY="$key" python3 - <<'PY'
import glob, hashlib, json, os, re, shutil, subprocess
site, version, key = (os.environ[k] for k in ("SITE", "VERSION", "KEY"))
name = f"Cambiar-{version}.zip"
zip_file = open(f"build/{name}", "rb").read()
sha = hashlib.sha256(zip_file).hexdigest()
notes = re.search(rf"^## {re.escape(version)} \(.*?\)\n(.*?)(?=^## |\Z)", open("CHANGELOG.md").read(), re.S | re.M).group(1).strip()
# src/update.rs checks exactly these lines.
signed = f"cambiar-update 1\n{version}\n{sha}\n{notes}".encode()
signature = subprocess.run(["swift", "tools/sign.swift", "sign", key], input=signed, stdout=subprocess.PIPE, check=True).stdout.decode().strip()

page = open(f"{site}/index.html").read()
page, links = re.subn(r"downloads/Cambiar-[\d.]+\.zip", f"downloads/{name}", page)
page, titles = re.subn(r"<h2>Cambiar [\d.]+</h2>", f"<h2>Cambiar {version}</h2>", page)
page, sizes = re.subn(r"<p>[\d.]+ MB\.", f"<p>{len(zip_file) / 1e6:.1f} MB.", page)
assert links and titles == 1 and sizes == 1, "The website's download section has changed: update release.sh to match."
for old in glob.glob(f"{site}/downloads/Cambiar-*.zip"): os.remove(old)
shutil.copy(f"build/{name}", f"{site}/downloads/{name}")
open(f"{site}/index.html", "w").write(page)
with open(f"{site}/latest.json", "w") as f: json.dump({"version": version, "sha256": sha, "notes": notes, "signature": signature}, f, indent=2, ensure_ascii=False)
PY
echo "Cambiar $version is in the website's folder. Commit and push the website to release it."
