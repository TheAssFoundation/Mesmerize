#!/bin/bash
# build.sh: a fresh package for the tests (the last test build of the same number is replaced)
cd "$(dirname "$0")/../../.."; D=dist-local/mesmerize-boot-safety-$(sed -n 's/^pkgver=//p' packaging/mesmerize-boot-safety/PKGBUILD)-$(sed -n 's/^pkgrel=//p' packaging/mesmerize-boot-safety/PKGBUILD); [ -d "$D" ] && rm -r "$D"
scripts/build-package.sh mesmerize-boot-safety > /dev/null 2>&1; ls "$PWD/$D"/*.zst
