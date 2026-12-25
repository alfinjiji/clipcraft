#ifndef RUNNER_PREVIEW_H_
#define RUNNER_PREVIEW_H_

#include <flutter_linux/flutter_linux.h>

// Shows engine frames through a Flutter texture. Answers "attach" on the
// "clipcraft/preview" channel with the texture id.
void preview_register(FlView* view);

#endif  // RUNNER_PREVIEW_H_
