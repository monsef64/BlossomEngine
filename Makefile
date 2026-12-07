CC ?= cc
CPPFLAGS += -Ivendor/raylib/include
CFLAGS ?= -O2
CFLAGS += -std=c99 -Wall -Wextra -Wpedantic
LDLIBS += vendor/raylib/lib/libraylib.a -lm -lpthread -ldl -lrt

TARGET := build/blossomengine

.PHONY: all clean
all: $(TARGET)

$(TARGET): src/main.c vendor/raylib/include/raylib.h vendor/raylib/lib/libraylib.a
	@mkdir -p $(@D)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(LDFLAGS) -o $@ src/main.c $(LDLIBS)

clean:
	rm -rf build
