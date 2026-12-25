#include "preview.h"

#include <atomic>

#include "screen.h"

extern "C" {
void cc_on_frame(void (*callback)(void*), void* user);
const void* cc_frame(const uint8_t** data, uint32_t* width, uint32_t* height);
void cc_frame_release(const void* frame);
}

struct _PreviewTexture {
  FlPixelBufferTexture parent_instance;
  // Flutter reads the pixels until the next copy, so the frame is kept until then.
  const void* held;
};

G_DECLARE_FINAL_TYPE(PreviewTexture, preview_texture, PREVIEW, TEXTURE,
                     FlPixelBufferTexture)
G_DEFINE_TYPE(PreviewTexture, preview_texture,
              fl_pixel_buffer_texture_get_type())

static gboolean preview_copy_pixels(FlPixelBufferTexture* texture,
                                    const uint8_t** buffer, uint32_t* width,
                                    uint32_t* height, GError** error) {
  static const uint8_t kBlack[4] = {0, 0, 0, 255};
  PreviewTexture* self = PREVIEW_TEXTURE(texture);
  const void* old = self->held;
  self->held = cc_frame(buffer, width, height);
  if (self->held == nullptr) {
    *buffer = kBlack;
    *width = *height = 1;
  }
  cc_frame_release(old);
  return TRUE;
}

static void preview_texture_dispose(GObject* object) {
  PreviewTexture* self = PREVIEW_TEXTURE(object);
  cc_frame_release(self->held);
  self->held = nullptr;
  G_OBJECT_CLASS(preview_texture_parent_class)->dispose(object);
}

static void preview_texture_class_init(PreviewTextureClass* klass) {
  FL_PIXEL_BUFFER_TEXTURE_CLASS(klass)->copy_pixels = preview_copy_pixels;
  G_OBJECT_CLASS(klass)->dispose = preview_texture_dispose;
}

static void preview_texture_init(PreviewTexture* self) { self->held = nullptr; }

// One view per process; these live until exit.
static FlTextureRegistrar* registrar = nullptr;
static PreviewTexture* preview = nullptr;
static std::atomic<bool> pending{false};

static gboolean mark_on_main(gpointer) {
  pending = false;
  if (preview != nullptr) {
    fl_texture_registrar_mark_texture_frame_available(registrar,
                                                      FL_TEXTURE(preview));
  }
  return G_SOURCE_REMOVE;
}

static void frame_ready(void*) {
  if (!pending.exchange(true)) {
    g_idle_add_full(G_PRIORITY_HIGH, mark_on_main, nullptr, nullptr);
  }
}

static void method_call(FlMethodChannel*, FlMethodCall* call, gpointer) {
  if (screen_call(call)) return;
  if (g_strcmp0(fl_method_call_get_name(call), "attach") != 0) {
    fl_method_call_respond_not_implemented(call, nullptr);
    return;
  }
  if (preview == nullptr) {
    preview = PREVIEW_TEXTURE(g_object_new(preview_texture_get_type(), nullptr));
    fl_texture_registrar_register_texture(registrar, FL_TEXTURE(preview));
    cc_on_frame(frame_ready, nullptr);
  }
  g_autoptr(FlValue) id =
      fl_value_new_int(fl_texture_get_id(FL_TEXTURE(preview)));
  fl_method_call_respond_success(call, id, nullptr);
}

void preview_register(FlView* view) {
  g_autoptr(FlPluginRegistrar) plugin =
      fl_plugin_registry_get_registrar_for_plugin(FL_PLUGIN_REGISTRY(view),
                                                  "ClipCraftPreview");
  registrar = FL_TEXTURE_REGISTRAR(
      g_object_ref(fl_plugin_registrar_get_texture_registrar(plugin)));
  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  static FlMethodChannel* channel = fl_method_channel_new(
      fl_plugin_registrar_get_messenger(plugin), "clipcraft/preview",
      FL_METHOD_CODEC(codec));
  fl_method_channel_set_method_call_handler(channel, method_call, nullptr,
                                            nullptr);
}
