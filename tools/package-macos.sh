#!/bin/bash
# Build artifacts only. This script never signs in to GitHub or uploads assets.
set -euo pipefail
cd "$(dirname "$0")/.."
test "$(uname -s)" = Darwin
version="$(target/release/sessionctl --version | cut -d' ' -f2)"
arch="$(uname -m)"
name="LoreTrail-v$version-macos-$arch"
base="dist/$name"
app="$base/LoreTrail.app"
test ! -e "$base"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/LoreTrail "$app/Contents/MacOS/"
cp target/release/{sessionctl,loretrail-cli} "$base/"
# Resolve the active build-script output from Cargo, including cached builds.
icons="$(cargo build --release --locked --workspace --message-format=json-render-diagnostics | python3 -c '
import json, pathlib, sys
paths = [pathlib.Path(m["out_dir"]) / "LoreTrail.iconset" for m in map(json.loads, sys.stdin)
         if m.get("reason") == "build-script-executed" and "session-desktop" in m["package_id"]]
if len(paths) != 1 or not paths[0].is_dir():
    raise SystemExit("Missing or ambiguous desktop iconset")
print(paths[0])
')"
iconutil -c icns "$icons" -o "$app/Contents/Resources/LoreTrail.icns"
test -s "$app/Contents/Resources/LoreTrail.icns"
cp LICENSE README*.md CONTRIBUTING.md "$base/"
mkdir -p "$base/docs" "$base/THIRD_PARTY"
cp docs/{接入与使用,架构与路线图,验证记录,compatibility}.md "$base/docs/"
mkdir -p "$base/docs/themes"
mkdir -p "$base/docs/skills/loretrail"
cp docs/skills/loretrail/SKILL.md "$base/docs/skills/loretrail/"
cp docs/themes.md docs/ai.md docs/cli.md "$base/docs/"
cp docs/architecture-{en,zh-CN,ja}.svg "$base/docs/"
cp docs/themes/{orbit,trail,iris,shoal,ember,aurora}.json "$base/docs/themes/"
cp docs/{dashboard,readers,themes,ai-review}.jpg docs/orbit-book.webp "$base/docs/"
cp THIRD_PARTY/*.txt THIRD_PARTY/说明.md "$base/THIRD_PARTY/"
git ls-files -z 'fixtures/providers/*.jsonl' | while IFS= read -r -d '' file; do
    mkdir -p "$base/$(dirname "$file")"
    cp "$file" "$base/$file"
done
test "$(find "$base/fixtures" -name '*.jsonl' | wc -l | tr -d ' ')" = 14
cargo metadata --locked --format-version 1 --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" > "$RUNNER_TEMP/meta.json"
python3 - "$RUNNER_TEMP/meta.json" "$base/THIRD_PARTY" <<'PY'
import json, sys, pathlib, re
root = pathlib.Path(sys.argv[2])
with (root/'dependencies.txt').open('w') as out:
    for p in json.load(open(sys.argv[1]))['packages']:
        if not p['source']: continue
        print(p['name'],p['version'],p['license'],p.get('repository') or '',file=out)
        for f in sorted(pathlib.Path(p['manifest_path']).parent.iterdir()):
            if re.fullmatch(r'(licen[cs]e|notice|copying|unlicense|copyright)([-._].*)?',f.name,re.I) and f.is_file() and not f.is_symlink() and f.stat().st_size < 524288:
                print(f.read_text(errors='replace'),file=out)
PY
cp -R "$base/THIRD_PARTY" "$app/Contents/Resources/"
cp LICENSE "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>LoreTrail</string>
<key>CFBundleIconFile</key><string>LoreTrail.icns</string>
<key>CFBundleName</key><string>LoreTrail</string>
<key>CFBundleIdentifier</key><string>io.github.clickyotter.loretrail</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
for bin in "$app/Contents/MacOS/LoreTrail" "$base/sessionctl" "$base/loretrail-cli"; do
    test "$(lipo -archs "$bin")" = "$arch"
    otool -L "$bin"
done
codesign --force --sign - "$base/sessionctl"
codesign --force --sign - "$base/loretrail-cli"
codesign --verify --strict "$base/loretrail-cli"
codesign --force --sign - "$app"
codesign --verify --strict --deep "$app"
test -x "$app/Contents/MacOS/LoreTrail"
"$app/Contents/MacOS/LoreTrail" --version | grep -F "$version"
"$base/sessionctl" --data-dir "$RUNNER_TEMP/test" doctor
"$base/sessionctl" --data-dir "$RUNNER_TEMP/test" search '上传 403' | python3 -c 'import json,sys; assert len(json.load(sys.stdin)) == 3'
cli_name="LoreTrail-CLI-v$version-macos-$arch"
cli="dist/$cli_name"
mkdir -p "$cli/docs/skills/loretrail"
cp "$base/loretrail-cli" LICENSE "$cli/"
cp -R "$base/THIRD_PARTY" "$cli/"
cp docs/cli.md "$cli/docs/"
cp docs/skills/loretrail/SKILL.md "$cli/docs/skills/loretrail/"
"$cli/loretrail-cli" --version | grep -Fx "loretrail-cli $version"
"$cli/loretrail-cli" --data-dir "$RUNNER_TEMP/test" recall '上传 403' --sessions | python3 -c 'import json,sys; assert len(json.load(sys.stdin)["items"]) == 3'
"$cli/loretrail-cli" --data-dir "$RUNNER_TEMP/test" connect codex --config "$RUNNER_TEMP/loretrail-test.toml" --sessions
"$cli/loretrail-cli" --data-dir "$RUNNER_TEMP/test" status codex | python3 -c 'import json,sys; assert json.load(sys.stdin)["access"]["sessions"]'
"$cli/loretrail-cli" --data-dir "$RUNNER_TEMP/test" disconnect codex
ditto -c -k --keepParent "$cli" "$cli.zip"
unzip -tq "$cli.zip"
ditto -c -k --keepParent "$base" "$base.zip"
unzip -tq "$base.zip"
hdiutil create -ov -volname LoreTrail -srcfolder "$base" -format UDZO "$base.dmg"
hdiutil verify "$base.dmg"
(cd dist && shasum -a 256 "$name.zip" "$name.dmg" "$cli_name.zip" > "$name.sha256")
