# Marble Flip key art

The cover and icon are original, hand-authored vector illustrations of Marble Flip’s coral and blue marbles. They draw the expressions, territory boundaries, pickup glyphs and motion trails with SVG paths and geometric shapes. They contain no third-party images, lettering, fonts, footage or linked resources.

Both SVG files are standalone artwork. From the repository root, regenerate the full-bleed, opaque PNGs with librsvg 2.63.4.

```sh
rsvg-convert -o store/icon.png store/icon.svg
rsvg-convert -o store/cover.png store/cover.svg
```

The icon is 1024 × 1024 and the cover is 1920 × 1080. Use `#FFDA55` for the cartridge shell.

Run `./scripts/export-mascots.sh store/icon.svg assets` to render the animated menu characters' separate textures. To reproduce the Store captures, run the capture command in the README. All five come from the actual renderer in src/gallery.rs. Copy the 1024×768 files named rush3, solo, duel, table and title to the matching Store paths, dropping the numeric suffixes (rush3 becomes rush).
