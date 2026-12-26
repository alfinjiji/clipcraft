#include "screen.h"

#include <gio/gio.h>
#include <gio/gunixfdlist.h>
#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <unistd.h>

#include <string>

extern "C" void cc_screen(const uint8_t* data, uint32_t width, uint32_t height,
                          uint32_t stride, bool blue);

static const char kDesktop[] = "org.freedesktop.portal.Desktop";
static const char kPath[] = "/org/freedesktop/portal/desktop";
static const char kCast[] = "org.freedesktop.portal.ScreenCast";

// One recording at a time. Everything but `on_*` runs on the main thread.
struct Sharing {
  // Answers carry this: one for an earlier recording must not touch the next.
  guint id = 0;
  GDBusConnection* bus = nullptr;
  FlMethodCall* asked = nullptr;  // answered once pictures come, or never will
  std::string session;
  guint answer = 0, closed = 0;
  int step = 0;
  pw_thread_loop* loop = nullptr;
  pw_context* context = nullptr;
  pw_core* core = nullptr;
  pw_stream* stream = nullptr;
  spa_hook listener = {};
  spa_video_info_raw format = {};
};
static Sharing* now = nullptr;

static bool current(gpointer id) {
  return now != nullptr && now->id == GPOINTER_TO_UINT(id);
}

static void reply(bool yes, const char* error = nullptr) {
  if (now == nullptr || now->asked == nullptr) return;
  if (error != nullptr) {
    fl_method_call_respond_error(now->asked, "screen", error, nullptr, nullptr);
  } else {
    g_autoptr(FlValue) v = fl_value_new_bool(yes);
    fl_method_call_respond_success(now->asked, v, nullptr);
  }
  g_clear_object(&now->asked);
}

static void stop() {
  if (now == nullptr) return;
  reply(false);
  if (now->loop != nullptr) pw_thread_loop_stop(now->loop);
  if (now->stream != nullptr) pw_stream_destroy(now->stream);
  if (now->core != nullptr) pw_core_disconnect(now->core);
  if (now->context != nullptr) pw_context_destroy(now->context);
  if (now->loop != nullptr) pw_thread_loop_destroy(now->loop);
  if (now->answer != 0) g_dbus_connection_signal_unsubscribe(now->bus, now->answer);
  if (now->closed != 0) g_dbus_connection_signal_unsubscribe(now->bus, now->closed);
  if (!now->session.empty()) {
    g_dbus_connection_call(now->bus, kDesktop, now->session.c_str(),
                           "org.freedesktop.portal.Session", "Close", nullptr,
                           nullptr, G_DBUS_CALL_FLAGS_NONE, -1, nullptr, nullptr,
                           nullptr);
  }
  g_clear_object(&now->bus);
  delete now;
  now = nullptr;
}

static void fail(const char* error) {
  reply(false, error);
  stop();
}

// ---- Pictures, on PipeWire's thread ----

static void on_format(void* data, uint32_t id, const spa_pod* param) {
  auto* s = static_cast<Sharing*>(data);
  if (param == nullptr || id != SPA_PARAM_Format) return;
  if (spa_format_video_raw_parse(param, &s->format) < 0) return;
  // Memory that can be read; not that of a graphics card.
  uint8_t room[512];
  spa_pod_builder b = SPA_POD_BUILDER_INIT(room, sizeof(room));
  const spa_pod* params[1] = {static_cast<const spa_pod*>(spa_pod_builder_add_object(
      &b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers,
      SPA_PARAM_BUFFERS_dataType,
      SPA_POD_CHOICE_FLAGS_Int((1 << SPA_DATA_MemPtr) | (1 << SPA_DATA_MemFd))))};
  pw_stream_update_params(s->stream, params, 1);
}

static void on_picture(void* data) {
  auto* s = static_cast<Sharing*>(data);
  pw_buffer* newest = nullptr;
  while (pw_buffer* b = pw_stream_dequeue_buffer(s->stream)) {
    if (newest != nullptr) pw_stream_queue_buffer(s->stream, newest);
    newest = b;
  }
  if (newest == nullptr) return;
  const spa_data& d = newest->buffer->datas[0];
  const uint32_t w = s->format.size.width, h = s->format.size.height;
  if (d.data != nullptr && d.chunk != nullptr && h > 0 && d.chunk->stride > 0 &&
      (d.chunk->flags & SPA_CHUNK_FLAG_CORRUPTED) == 0) {
    const uint64_t stride = d.chunk->stride, offset = d.chunk->offset;
    if (stride >= uint64_t{w} * 4 && offset + stride * h <= d.maxsize && d.chunk->size > 0) {
      const auto f = s->format.format;
      cc_screen(static_cast<const uint8_t*>(d.data) + offset, w, h, stride,
                f == SPA_VIDEO_FORMAT_BGRx || f == SPA_VIDEO_FORMAT_BGRA);
    }
  }
  pw_stream_queue_buffer(s->stream, newest);
}

static void on_state(void*, pw_stream_state, pw_stream_state state, const char*) {
  if (state == PW_STREAM_STATE_ERROR || state == PW_STREAM_STATE_UNCONNECTED) {
    cc_screen(nullptr, 0, 0, 0, false);
  }
}

static bool listen(int fd, uint32_t node) {
  static const pw_stream_events kEvents = [] {
    pw_stream_events e = {};
    e.version = PW_VERSION_STREAM_EVENTS;
    e.state_changed = on_state;
    e.param_changed = on_format;
    e.process = on_picture;
    return e;
  }();
  pw_init(nullptr, nullptr);
  now->loop = pw_thread_loop_new("screen", nullptr);
  now->context = now->loop == nullptr ? nullptr
                                      : pw_context_new(pw_thread_loop_get_loop(now->loop), nullptr, 0);
  // Takes the descriptor in any case.
  now->core = now->context == nullptr ? (close(fd), nullptr)
                                      : pw_context_connect_fd(now->context, fd, nullptr, 0);
  if (now->core == nullptr) return false;
  now->stream = pw_stream_new(
      now->core, "ClipCraft",
      pw_properties_new(PW_KEY_MEDIA_TYPE, "Video", PW_KEY_MEDIA_CATEGORY, "Capture",
                        PW_KEY_MEDIA_ROLE, "Screen", nullptr));
  if (now->stream == nullptr) return false;
  pw_stream_add_listener(now->stream, &now->listener, &kEvents, now);
  uint8_t room[1024];
  spa_pod_builder b = SPA_POD_BUILDER_INIT(room, sizeof(room));
  const spa_rectangle size = SPA_RECTANGLE(1920, 1080), least = SPA_RECTANGLE(1, 1),
                      most = SPA_RECTANGLE(16384, 16384);
  const spa_fraction rate = SPA_FRACTION(30, 1), any = SPA_FRACTION(0, 1),
                     fast = SPA_FRACTION(240, 1);
  const spa_pod* params[1] = {static_cast<const spa_pod*>(spa_pod_builder_add_object(
      &b, SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat, SPA_FORMAT_mediaType,
      SPA_POD_Id(SPA_MEDIA_TYPE_video), SPA_FORMAT_mediaSubtype,
      SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw), SPA_FORMAT_VIDEO_format,
      SPA_POD_CHOICE_ENUM_Id(5, SPA_VIDEO_FORMAT_BGRx, SPA_VIDEO_FORMAT_BGRx,
                             SPA_VIDEO_FORMAT_BGRA, SPA_VIDEO_FORMAT_RGBx,
                             SPA_VIDEO_FORMAT_RGBA),
      SPA_FORMAT_VIDEO_size, SPA_POD_CHOICE_RANGE_Rectangle(&size, &least, &most),
      SPA_FORMAT_VIDEO_framerate, SPA_POD_CHOICE_RANGE_Fraction(&rate, &any, &fast)))};
  const auto flags = static_cast<pw_stream_flags>(PW_STREAM_FLAG_AUTOCONNECT |
                                                  PW_STREAM_FLAG_MAP_BUFFERS);
  return pw_stream_connect(now->stream, PW_DIRECTION_INPUT, node, flags, params, 1) == 0 &&
         pw_thread_loop_start(now->loop) == 0;
}

// ---- Asking, on the main thread ----

static void next(GVariant* results);

static void on_answer(GDBusConnection*, const gchar*, const gchar*, const gchar*,
                      const gchar*, GVariant* parameters, gpointer data) {
  if (!current(data)) return;
  g_dbus_connection_signal_unsubscribe(now->bus, now->answer);
  now->answer = 0;
  guint32 code = 2;
  g_autoptr(GVariant) results = nullptr;
  if (g_variant_is_of_type(parameters, G_VARIANT_TYPE("(ua{sv})"))) {
    g_variant_get(parameters, "(u@a{sv})", &code, &results);
  }
  if (code == 1) return stop();  // The person changed their mind.
  if (code != 0) return fail("The desktop did not share the screen");
  next(results);
}

static void on_asked(GObject* bus, GAsyncResult* result, gpointer data) {
  g_autoptr(GError) error = nullptr;
  g_autoptr(GVariant) r = g_dbus_connection_call_finish(G_DBUS_CONNECTION(bus), result, &error);
  if (r == nullptr && current(data)) fail("The desktop cannot share the screen");
}

// Calls the desktop, whose answer comes later as a signal. `given` comes
// before the options in the call.
static void ask(const char* method, const char* given, GVariantBuilder* options) {
  static int count = 0;
  g_autofree gchar* token = g_strdup_printf("clipcraft%d", ++count);
  g_autofree gchar* sender = g_strdup(g_dbus_connection_get_unique_name(now->bus) + 1);
  g_strdelimit(sender, ".", '_');
  g_autofree gchar* path = g_strdup_printf("%s/request/%s/%s", kPath, sender, token);
  now->answer = g_dbus_connection_signal_subscribe(
      now->bus, kDesktop, "org.freedesktop.portal.Request", "Response", path, nullptr,
      G_DBUS_SIGNAL_FLAGS_NONE, on_answer, GUINT_TO_POINTER(now->id), nullptr);
  g_variant_builder_add(options, "{sv}", "handle_token", g_variant_new_string(token));
  GVariant* arguments;
  if (given == nullptr) {
    arguments = g_variant_new("(a{sv})", options);
  } else if (g_strcmp0(method, "Start") == 0) {
    arguments = g_variant_new("(osa{sv})", given, "", options);
  } else {
    arguments = g_variant_new("(oa{sv})", given, options);
  }
  g_dbus_connection_call(now->bus, kDesktop, kPath, kCast, method, arguments, nullptr,
                         G_DBUS_CALL_FLAGS_NONE, -1, nullptr, on_asked,
                         GUINT_TO_POINTER(now->id));
}

static void on_closed(GDBusConnection*, const gchar*, const gchar*, const gchar*,
                      const gchar*, GVariant*, gpointer) {
  cc_screen(nullptr, 0, 0, 0, false);
}

static uint32_t wanted_node = 0;

static void on_remote(GObject* bus, GAsyncResult* result, gpointer data) {
  g_autoptr(GUnixFDList) list = nullptr;
  g_autoptr(GVariant) r = g_dbus_connection_call_with_unix_fd_list_finish(
      G_DBUS_CONNECTION(bus), &list, result, nullptr);
  if (!current(data)) return;
  gint32 index = -1;
  if (r != nullptr) g_variant_get(r, "(h)", &index);
  const int fd = list == nullptr ? -1 : g_unix_fd_list_get(list, index, nullptr);
  if (fd < 0 || !listen(fd, wanted_node)) return fail("The desktop shares no pictures");
  reply(true);
}

static void next(GVariant* results) {
  GVariantBuilder options;
  g_variant_builder_init(&options, G_VARIANT_TYPE("a{sv}"));
  switch (++now->step) {
    case 1: {
      const gchar* session = nullptr;
      if (!g_variant_lookup(results, "session_handle", "&s", &session) ||
          !g_variant_is_object_path(session)) {
        g_variant_builder_clear(&options);
        return fail("The desktop cannot share the screen");
      }
      now->session = session;
      now->closed = g_dbus_connection_signal_subscribe(
          now->bus, kDesktop, "org.freedesktop.portal.Session", "Closed", session, nullptr,
          G_DBUS_SIGNAL_FLAGS_NONE, on_closed, now, nullptr);
      g_variant_builder_add(&options, "{sv}", "types", g_variant_new_uint32(1 | 2));
      g_autoptr(GVariant) modes = nullptr;
      g_autoptr(GVariant) all = g_dbus_connection_call_sync(
          now->bus, kDesktop, kPath, "org.freedesktop.DBus.Properties", "Get",
          g_variant_new("(ss)", kCast, "AvailableCursorModes"), G_VARIANT_TYPE("(v)"),
          G_DBUS_CALL_FLAGS_NONE, 1000, nullptr, nullptr);
      if (all != nullptr) g_variant_get(all, "(v)", &modes);
      if (modes != nullptr && g_variant_is_of_type(modes, G_VARIANT_TYPE_UINT32) &&
          (g_variant_get_uint32(modes) & 2) != 0) {
        g_variant_builder_add(&options, "{sv}", "cursor_mode", g_variant_new_uint32(2));
      }
      return ask("SelectSources", session, &options);
    }
    case 2:
      return ask("Start", now->session.c_str(), &options);
    default: {
      g_autoptr(GVariant) streams =
          g_variant_lookup_value(results, "streams", G_VARIANT_TYPE("a(ua{sv})"));
      if (streams == nullptr || g_variant_n_children(streams) == 0) {
        g_variant_builder_clear(&options);
        return fail("The desktop shares no pictures");
      }
      g_autoptr(GVariant) first = g_variant_get_child_value(streams, 0);
      g_variant_get_child(first, 0, "u", &wanted_node);
      g_dbus_connection_call_with_unix_fd_list(
          now->bus, kDesktop, kPath, kCast, "OpenPipeWireRemote",
          g_variant_new("(oa{sv})", now->session.c_str(), &options), G_VARIANT_TYPE("(h)"),
          G_DBUS_CALL_FLAGS_NONE, -1, nullptr, nullptr, on_remote,
          GUINT_TO_POINTER(now->id));
    }
  }
}

static void on_there(GObject* bus, GAsyncResult* result, gpointer data) {
  g_autoptr(FlMethodCall) call = FL_METHOD_CALL(data);
  g_autoptr(GVariant) r =
      g_dbus_connection_call_finish(G_DBUS_CONNECTION(bus), result, nullptr);
  g_autoptr(GVariant) types = nullptr;
  if (r != nullptr) g_variant_get(r, "(v)", &types);
  const bool there = types != nullptr && g_variant_is_of_type(types, G_VARIANT_TYPE_UINT32) &&
                     g_variant_get_uint32(types) != 0;
  g_autoptr(FlValue) v = fl_value_new_bool(there);
  fl_method_call_respond_success(call, v, nullptr);
}

bool screen_call(FlMethodCall* call) {
  const gchar* name = fl_method_call_get_name(call);
  if (g_strcmp0(name, "screen_stop") == 0) {
    stop();
    fl_method_call_respond_success(call, nullptr, nullptr);
    return true;
  }
  const bool start = g_strcmp0(name, "screen_start") == 0;
  if (!start && g_strcmp0(name, "screen_there") != 0) return false;
  GDBusConnection* bus = g_bus_get_sync(G_BUS_TYPE_SESSION, nullptr, nullptr);
  if (bus == nullptr) {
    g_autoptr(FlValue) v = fl_value_new_bool(false);
    fl_method_call_respond_success(call, v, nullptr);
    return true;
  }
  if (!start) {
    g_dbus_connection_call(bus, kDesktop, kPath, "org.freedesktop.DBus.Properties", "Get",
                           g_variant_new("(ss)", kCast, "AvailableSourceTypes"),
                           G_VARIANT_TYPE("(v)"), G_DBUS_CALL_FLAGS_NONE, 5000, nullptr,
                           on_there, g_object_ref(call));
    g_object_unref(bus);
    return true;
  }
  static guint count = 0;
  stop();
  now = new Sharing();
  now->id = ++count;
  now->bus = bus;
  now->asked = FL_METHOD_CALL(g_object_ref(call));
  GVariantBuilder options;
  g_variant_builder_init(&options, G_VARIANT_TYPE("a{sv}"));
  g_variant_builder_add(&options, "{sv}", "session_handle_token",
                        g_variant_new_take_string(g_strdup_printf("clipcraft%u", count)));
  ask("CreateSession", nullptr, &options);
  return true;
}
