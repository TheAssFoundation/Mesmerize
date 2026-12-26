# Part of Mesmerize: arch-update (command, menu entry and tray) shows every step. See /usr/share/doc/mesmerize-update.
if [ -r /usr/lib/mesmerize/update-lib/common.sh ]; then
  export ARCH_UPDATE_LIBDIR=/usr/lib/mesmerize/update-lib
fi
