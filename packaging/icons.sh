#!/bin/sh
. "$(dirname "$0")/common.sh"

require_icon
out="$ROOT/dist/icons"
rm -rf "$out"
mkdir -p "$out/png"
for size in 16 24 32 48 64 128 256 512 1024; do
  grid="--grid"
  [ "$size" -le 32 ] && grid=""
  (cd "$ROOT" && cargo xtask resize "$ROOT/assets/app-icon/icon.png" "$out/png/$size.png" "$size" $grid)
done

(cd "$ROOT" && cargo xtask ico "$out/$APP.ico" "$out/png/16.png" "$out/png/24.png" "$out/png/32.png" "$out/png/48.png" "$out/png/64.png" "$out/png/256.png")

if command -v iconutil >/dev/null 2>&1; then
  set_dir="$out/$APP.iconset"
  mkdir -p "$set_dir"
  for size in 16 32 128 256 512; do
    cp "$out/png/$size.png" "$set_dir/icon_${size}x${size}.png"
    double=$((size * 2))
    cp "$out/png/$double.png" "$set_dir/icon_${size}x${size}@2x.png"
  done
  iconutil --convert icns --output "$out/$APP.icns" "$set_dir"
fi

icon_doc="$out/AppIcon.icon"
mkdir -p "$icon_doc/Assets"
cp "$ROOT/assets/app-icon/icon.png" "$icon_doc/Assets/icon.png"
cat >"$icon_doc/icon.json" <<'JSON'
{
  "groups" : [
    {
      "layers" : [
        {
          "image-name" : "icon.png",
          "name" : "icon"
        }
      ]
    }
  ],
  "supported-platforms" : {
    "squares" : "shared"
  }
}
JSON
echo "icons: $out"
