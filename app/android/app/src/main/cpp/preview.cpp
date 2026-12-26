// Gives the engine the surface behind a Flutter texture to draw into. Where that does not work,
// copies the engine's frames there.
#include <android/native_window_jni.h>
#include <jni.h>

#include <algorithm>
#include <cstring>
#include <mutex>

extern "C" {
void cc_android_init(void* vm, void* context);
void cc_on_frame(void (*callback)(void*), void* user);
const void* cc_frame(const uint8_t** data, uint32_t* width, uint32_t* height);
void cc_frame_release(const void* frame);
bool cc_window(ANativeWindow* window, uint32_t width, uint32_t height);
bool cc_straight();
}

namespace {
JavaVM* vm = nullptr;
jclass bridge = nullptr;
jmethodID on_size = nullptr;

std::mutex lock;
ANativeWindow* window = nullptr;
uint32_t surface_w = 0, surface_h = 0;  // Size the surface was made for.

// The preview thread outlives every surface, so it stays attached until it ends.
struct Attached {
  JNIEnv* env = nullptr;
  Attached() { vm->AttachCurrentThread(&env, nullptr); }
  ~Attached() { vm->DetachCurrentThread(); }
};

void draw() {
  const uint8_t* data;
  uint32_t w, h;
  const void* frame = cc_frame(&data, &w, &h);
  if (frame == nullptr) return;
  bool resize = false;
  {
    std::lock_guard<std::mutex> hold(lock);
    if (window == nullptr || w != surface_w || h != surface_h) {
      resize = true;
    } else if (!cc_straight()) {
      // The engine may have tried, and left another format behind.
      ANativeWindow_setBuffersGeometry(window, w, h, WINDOW_FORMAT_RGBA_8888);
      ANativeWindow_Buffer out;
      if (ANativeWindow_lock(window, &out, nullptr) == 0) {
        auto* to = static_cast<uint8_t*>(out.bits);
        const size_t row = std::min<size_t>(w, out.width) * 4;
        for (uint32_t y = 0; y < std::min<uint32_t>(h, out.height); y++) {
          memcpy(to + static_cast<size_t>(y) * out.stride * 4, data + static_cast<size_t>(y) * w * 4, row);
        }
        ANativeWindow_unlockAndPost(window);
      }
    }
  }
  cc_frame_release(frame);
  if (resize) {
    // Kotlin answers with setSurface, which draws this frame again.
    thread_local Attached thread;
    thread.env->CallStaticVoidMethod(bridge, on_size, static_cast<jint>(w), static_cast<jint>(h));
    if (thread.env->ExceptionCheck()) thread.env->ExceptionClear();
  }
}
}  // namespace

extern "C" JNIEXPORT void JNICALL
Java_dev_clipcraft_clipcraft_Native_init(JNIEnv* env, jclass type, jobject context) {
  env->GetJavaVM(&vm);
  bridge = static_cast<jclass>(env->NewGlobalRef(type));
  on_size = env->GetStaticMethodID(type, "onSize", "(II)V");
  cc_android_init(vm, env->NewGlobalRef(context));
}

extern "C" JNIEXPORT void JNICALL
Java_dev_clipcraft_clipcraft_Native_start(JNIEnv*, jclass) {
  cc_on_frame([](void*) { draw(); }, nullptr);
}

extern "C" JNIEXPORT void JNICALL
Java_dev_clipcraft_clipcraft_Native_setSurface(JNIEnv* env, jclass, jobject surface, jint w, jint h) {
  {
    std::lock_guard<std::mutex> hold(lock);
    ANativeWindow* old = window;
    window = surface == nullptr ? nullptr : ANativeWindow_fromSurface(env, surface);
    surface_w = w;
    surface_h = h;
    if (window != nullptr) {
      ANativeWindow_setBuffersGeometry(window, w, h, WINDOW_FORMAT_RGBA_8888);
    }
    // Returns when the engine has let go of the old one.
    cc_window(window, w, h);
    if (old != nullptr) ANativeWindow_release(old);
  }
  if (surface != nullptr) draw();
}
