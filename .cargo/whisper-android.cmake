# cmake-rs supplies Android and the processor, but the Tauri lane supplies
# NDK_HOME rather than CMake's ANDROID_NDK_ROOT. Run before language detection.
if(NOT CMAKE_SYSTEM_NAME STREQUAL "Android")
    return()
endif()
include_guard(GLOBAL)
# Keep the library-only build when a changed NDK compiler forces CMake to
# reconfigure. The vendored crate does not ship these standalone subprojects.
set(WHISPER_BUILD_TESTS OFF CACHE BOOL "Build standalone whisper tests" FORCE)
set(WHISPER_BUILD_EXAMPLES OFF CACHE BOOL "Build standalone whisper examples" FORCE)
if(NOT CMAKE_ANDROID_NDK AND IS_DIRECTORY "$ENV{NDK_HOME}")
    file(TO_CMAKE_PATH "$ENV{NDK_HOME}" CMAKE_ANDROID_NDK)
endif()
if(NOT CMAKE_SYSTEM_VERSION)
    set(CMAKE_SYSTEM_VERSION 26) # app minSdk
endif()
set(CMAKE_ANDROID_STL_TYPE c++_shared)

# whisper-rs-sys 0.15.0 emits -l static=ggml-blas based on the Rust
# build HOST. Android uses ggml-cpu and has no Accelerate backend. Supply
# a symbol-free archive only for that redundant macOS-host link directive.
# Any real dependency on BLAS symbols must still fail at link time.
if((CMAKE_HOST_APPLE OR "$ENV{HOST}" MATCHES "apple-darwin$") AND NOT GGML_BLAS)
    file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/unused-blas.c" "/* No BLAS on Android. */\n")
    # Create the target after project() has enabled the target compiler.
    cmake_language(DEFER CALL add_library ggml-blas STATIC "${CMAKE_CURRENT_BINARY_DIR}/unused-blas.c")
endif()
