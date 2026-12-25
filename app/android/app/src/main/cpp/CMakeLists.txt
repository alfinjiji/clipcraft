cmake_minimum_required(VERSION 3.22)
project(preview CXX)
add_library(engine SHARED IMPORTED)
set_target_properties(engine PROPERTIES IMPORTED_LOCATION
  "${CMAKE_CURRENT_SOURCE_DIR}/../jniLibs/${ANDROID_ABI}/libclipcraft_engine.so"
  IMPORTED_NO_SONAME TRUE)
add_library(preview SHARED preview.cpp)
target_compile_options(preview PRIVATE -Wall -Wextra -Werror)
target_link_libraries(preview engine android)
