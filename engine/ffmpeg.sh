# FFmpeg as the Android, Windows and macOS apps contain it: LGPL parts only, no network, only
# the encoders that are named. Sourced by android.sh, windows.sh and macos.sh inside engine/.
VERSION=6.1.7 # Take the newest 6.1 patch release: it reads untrusted files.
SHA=c04e4d8bce99c05fa039355ec2789eeb7a4dbf2f9ba37669081df6b16412889b
WORK="$PWD/target/ffmpeg-$VERSION"
LIBS="avutil swresample swscale avcodec avformat"
PARTS=(--enable-shared --disable-static --enable-pic
  --disable-programs --disable-doc --disable-debug --disable-autodetect --enable-zlib
  --disable-network --disable-avdevice --disable-avfilter --disable-postproc
  --disable-protocols --enable-protocol=file,fd
  --disable-encoders --disable-muxers --enable-muxer=mp4,mov)

mkdir -p "$WORK"
if [ ! -d "$WORK/src" ]; then
  curl -sSfL "https://codeload.github.com/FFmpeg/FFmpeg/tar.gz/refs/tags/n$VERSION" -o "$WORK/src.tgz"
  echo "$SHA  $WORK/src.tgz" | shasum -a 256 -c -
  mkdir "$WORK/part" && tar xzf "$WORK/src.tgz" -C "$WORK/part" --strip-components=1
  mv "$WORK/part" "$WORK/src"
fi
