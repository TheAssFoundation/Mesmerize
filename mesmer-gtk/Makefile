# libmesmer-gtk.so: only the headers of GTK 3 are needed, GTK itself is not linked. The protocol file is from wayland-protocols (MIT).
XML := src/ext-background-effect-v1.xml
B ?= build
CFLAGS ?= -O2 -g
$(B)/libmesmer-gtk.so: src/mesmer-gtk.c $(XML)
	mkdir -p $(B)
	wayland-scanner client-header $(XML) $(B)/ext-background-effect-v1-client-protocol.h
	wayland-scanner private-code $(XML) $(B)/protocol.c
	$(CC) $(CFLAGS) $(LDFLAGS) -Wall -Wextra -fPIC -shared -fvisibility=hidden -I$(B) $$(pkg-config --cflags gtk+-3.0) \
	  -o $@ src/mesmer-gtk.c $(B)/protocol.c -Wl,--as-needed -lwayland-client -lgio-2.0 -lgobject-2.0 -lglib-2.0 -lm
