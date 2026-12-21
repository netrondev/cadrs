#!/usr/bin/env bash
# Try cadrs's OpenXR path without a headset and without root: builds the Khronos OpenXR loader
# and Monado (in-process, its simulated headset, its null compositor: no window, no hardware)
# under target/xr-runtime, then runs `cadrs --xr` against them.
#
#   tools/xr_monado.sh            fetch (if missing), build, run
#   tools/xr_monado.sh --build    fetch and build only
#
# Needs cmake, ninja, git, a C/C++ compiler, Vulkan headers and glslangValidator (all on the
# build machine). Monado's optional OpenCV, SDL2 and libusb drivers are turned off.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
dir=$root/target/xr-runtime
prefix=$dir/prefix
mkdir -p "$dir"
cd "$dir"

fetch() { # name url [branch]
    [ -d "$1" ] && return
    timeout 600 git clone -q --depth 1 ${3:+--branch "$3"} "$2" "$1"
}
fetch openxr-sdk https://github.com/KhronosGroup/OpenXR-SDK.git
fetch monado https://gitlab.freedesktop.org/monado/monado.git
fetch eigen https://gitlab.com/libeigen/eigen.git 3.4.0

if [ ! -e "$prefix/lib/libopenxr_loader.so.1" ]; then
    timeout 900 cmake -S openxr-sdk -B build-sdk -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DBUILD_TESTS=OFF -DDYNAMIC_LOADER=ON -DCMAKE_INSTALL_PREFIX="$prefix"
    timeout 1800 ninja -C build-sdk install
fi

if [ ! -e "$prefix/share/eigen3/cmake/Eigen3Config.cmake" ]; then
    timeout 600 cmake -S eigen -B build-eigen -G Ninja -DCMAKE_INSTALL_PREFIX="$prefix" \
        -DBUILD_TESTING=OFF -DEIGEN_BUILD_DOC=OFF
    timeout 600 ninja -C build-eigen install
fi

if [ ! -d build-monado ] || ! ls build-monado/openxr_monado*.json > /dev/null 2>&1; then
    timeout 900 cmake -S monado -B build-monado -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_PREFIX_PATH="$prefix" \
        -DXRT_FEATURE_SERVICE=OFF \
        -DXRT_HAVE_OPENCV=OFF -DXRT_HAVE_SDL2=OFF -DXRT_HAVE_LIBUSB=OFF \
        -DXRT_BUILD_DRIVER_SIMULATED=ON \
        -DXRT_FEATURE_COMPOSITOR_NULL=ON
    timeout 3600 ninja -C build-monado
fi

manifest=$(ls "$dir"/build-monado/openxr_monado*.json | head -1)
echo "loader:  $prefix/lib/libopenxr_loader.so.1"
echo "runtime: $manifest"
[ "${1:-}" = --build ] && exit 0

cd "$root"
timeout 3600 cargo build -r -p cadrs -F xr
export XR_RUNTIME_JSON=$manifest
export LD_LIBRARY_PATH=$prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
# Monado's simulated headset, its null compositor (frames taken, nothing shown).
export SIMULATED_ENABLE=1 XRT_COMPOSITOR_NULL=1
exec timeout 120 target/release/cadrs --xr
