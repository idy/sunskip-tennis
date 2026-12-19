# Store artwork

The two original ImageGen illustrations in `source/` are the export masters. The cover shows Rin lunging for a forehand against Mio on the island court. The icon uses the same character in a new square composition with a yellow ball and lightning visor. The eight gameplay images come from the native preview in Chinese with the handheld (lite) renderer and no image overlays or retouching.

Use ImageMagick 7 and the release build from the project root to reproduce all ten exports.

```sh
magick store/source/key-art.png -resize '1920x1080!' -strip -depth 8 PNG24:store/cover.png
magick store/source/portrait.png -resize 512x512 -strip -depth 8 PNG24:store/icon.png
GIZLET_LANG=zh-CN SUNSKIP_LITE=1 SUNSKIP_CAPTURE=target/captures ./scripts/dev.sh run --release
cp target/captures/rally.png target/captures/doubles.png target/captures/select.png target/captures/arcade.png target/captures/results.png store/
cp target/captures/cut.png store/smash.png
cp target/captures/cup_select.png store/cup.png
cp target/captures/court1.png store/clay.png
```
