#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Run from a checkout assembled by fetch-sources.sh. Keep the hardware
# tests separate so an unavailable render node never counts as a pass.
set -eu
cd "$(dirname "$(readlink -f "$0")")/../.."

case ${1:-} in
    cpu)
        python3 -B -m unittest discover -s tools/distro/tests -p 'test_*.py'
        (cd cosmic-comp
         cargo test --locked --lib -p cosmic-comp -p cosmic-comp-config -p cosmic-comp-color
         cargo test --locked -p cosmic-hdr
         cargo test --locked -p cosmic-comp-color --test '*')
        (cd smithay
         cargo test --lib --no-default-features \
             --features backend_drm,backend_gbm,backend_egl,renderer_gl,wayland_frontend)
        # Separate calls keep each binary's own libcosmic feature set.
        (cd cosmic-settings
         cargo test --locked -p cosmic-settings
         cargo test --locked -p cosmic-hdr-applet)
        ;;
    mesa)
        cd cosmic-comp
        EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe \
            HDR_TESTS_SURFACELESS=1 cargo test --locked -p cosmic-comp-color \
            --test capture_shader --test output_shader --test surface_shader --test material_shaders -- --include-ignored
        ;;
    gpu)
        cd cosmic-comp
        HDR_TESTS_REQUIRE_GPU=1 cargo test --locked -p cosmic-comp-color \
            --test capture_shader --test output_shader --test surface_shader --test material_shaders --test yuv_import \
            -- --include-ignored --nocapture
        ;;
    vrr-live)
        # In the running Mesmerize session, at the display: all three
        # adaptive sync modes through the CLI, the compositor, the kernel and
        # the owner's eyes. Changes the output's VRR mode and restores it.
        shift
        python3 -B packaging/ci/vrr-modes-live.py "$@"
        ;;
    *) echo "usage: $0 cpu|mesa|gpu|vrr-live [vrr-modes-live.py options]" >&2; exit 2 ;;
esac
