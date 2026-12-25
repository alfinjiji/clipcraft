#ifndef RUNNER_PREVIEW_H_
#define RUNNER_PREVIEW_H_

#include <flutter/flutter_engine.h>

// Shows the engine's frames as a Flutter texture and answers "clipcraft/preview".
void PreviewRegister(flutter::FlutterEngine* engine);

#endif  // RUNNER_PREVIEW_H_
