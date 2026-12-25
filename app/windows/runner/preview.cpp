#include "preview.h"

#include <flutter/method_channel.h>
#include <flutter/standard_method_codec.h>
#include <flutter_plugin_registrar.h>
#include <flutter_texture_registrar.h>
#include <windows.h>

#include <memory>

namespace {

using OnFrame = void (*)(void (*)(void*), void*);
using TakeFrame = const void* (*)(const uint8_t**, uint32_t*, uint32_t*);
using ReleaseFrame = void (*)(const void*);

// One window per process; these live until exit.
TakeFrame take_frame = nullptr;
ReleaseFrame release_frame = nullptr;
FlutterDesktopTextureRegistrarRef textures = nullptr;
int64_t texture = -1;
std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>> channel;

void Release(void* frame) { release_frame(frame); }

const FlutterDesktopPixelBuffer* CopyPixels(size_t, size_t, void*) {
  static const uint8_t kBlack[4] = {0, 0, 0, 255};
  // Only the raster thread comes here, and it reads the buffer before it asks again.
  static FlutterDesktopPixelBuffer out;
  uint32_t width = 1, height = 1;
  const uint8_t* data = kBlack;
  const void* frame = take_frame(&data, &width, &height);
  out.buffer = frame != nullptr ? data : kBlack;
  out.width = frame != nullptr ? width : 1;
  out.height = frame != nullptr ? height : 1;
  out.release_callback = frame != nullptr ? Release : nullptr;
  out.release_context = const_cast<void*>(frame);
  return &out;
}

void FrameReady(void*) {
  FlutterDesktopTextureRegistrarMarkExternalTextureFrameAvailable(textures,
                                                                  texture);
}

bool Attach() {
  if (texture >= 0) return true;
  // Dart has loaded and started the engine before it asks for the texture.
  HMODULE engine = GetModuleHandleW(L"clipcraft_engine.dll");
  if (engine == nullptr) return false;
  auto on_frame =
      reinterpret_cast<OnFrame>(GetProcAddress(engine, "cc_on_frame"));
  take_frame = reinterpret_cast<TakeFrame>(GetProcAddress(engine, "cc_frame"));
  release_frame = reinterpret_cast<ReleaseFrame>(
      GetProcAddress(engine, "cc_frame_release"));
  if (!on_frame || !take_frame || !release_frame) return false;
  FlutterDesktopTextureInfo info = {};
  info.type = kFlutterDesktopPixelBufferTexture;
  info.pixel_buffer_config.callback = CopyPixels;
  texture =
      FlutterDesktopTextureRegistrarRegisterExternalTexture(textures, &info);
  if (texture < 0) return false;
  on_frame(FrameReady, nullptr);
  return true;
}

}  // namespace

void PreviewRegister(flutter::FlutterEngine* engine) {
  textures = FlutterDesktopRegistrarGetTextureRegistrar(
      engine->GetRegistrarForPlugin("ClipCraftPreview"));
  channel = std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
      engine->messenger(), "clipcraft/preview",
      &flutter::StandardMethodCodec::GetInstance());
  channel->SetMethodCallHandler([](const auto& call, auto result) {
    if (call.method_name() != "attach") {
      result->NotImplemented();
    } else if (Attach()) {
      result->Success(flutter::EncodableValue(texture));
    } else {
      result->Error("preview", "The preview could not start");
    }
  });
}
