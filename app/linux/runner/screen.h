#ifndef RUNNER_SCREEN_H_
#define RUNNER_SCREEN_H_

#include <flutter_linux/flutter_linux.h>

// Gets pictures of the screen from the desktop, which first asks the person
// what to share, and hands them to the engine. Answers "screen_there",
// "screen_start" and "screen_stop"; returns false for any other call.
bool screen_call(FlMethodCall* call);

#endif  // RUNNER_SCREEN_H_
