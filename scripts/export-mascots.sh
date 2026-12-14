#!/usr/bin/env bash
# Render transparent sprites directly from the shared vector faces in the Store icon.
# Run from the project root. Arguments are the source SVG and an output directory.
set -euo pipefail
source_svg="${1:-store/icon.svg}"
output="${2:-assets}"
mkdir -p "$output"
render_face() {
    local face="$1" name="$2" placement="$3"
    {
        printf '%s\n' '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="512" height="512" viewBox="0 0 512 512" stroke-linejoin="round" stroke-linecap="round">'
        # The first definitions block contains both character designs and their paint.
        sed -n '/^<defs>$/,/^<\/defs>$/p; /^<\/defs>$/q' "$source_svg"
        printf '<use xlink:href="#%s" transform="%s"/>\n</svg>\n' "$face" "$placement"
    } | rsvg-convert -o "$output/$name.png"
}
render_face chomper red 'translate(254 250) rotate(-24) scale(.72)'
render_face runner blue 'translate(257 250) rotate(13) scale(1.14)'
