# Store artwork

The two original ImageGen illustrations in `source/` are the export masters. The cover shows Rin lunging for a forehand against Mio on the island court. The icon uses the same character in a new square composition with a yellow ball and lightning visor. The five gameplay images come from the native preview in Chinese with no image overlays or retouching.

Use ImageMagick 7 and the release build from the project root to reproduce all seven exports.

```sh
magick store/source/key-art.png -resize '1920x1080!' -strip -depth 8 PNG24:store/cover.png
magick store/source/portrait.png -resize 512x512 -strip -depth 8 PNG24:store/icon.png
GIZLET_LANG=zh-CN SUNSKIP_CAPTURE=target/captures ./scripts/dev.sh run --release
cp target/captures/exchange12.png store/rally.png
cp target/captures/cut.png store/smash.png
cp target/captures/select.png target/captures/cup.png target/captures/results.png store/
```
