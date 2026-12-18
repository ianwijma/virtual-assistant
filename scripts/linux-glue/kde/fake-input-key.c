// Test tool: presses a key combination in the KWin of THIS test session, through
// KWin's org_kde_kwin_fake_input Wayland protocol. It talks to $WAYLAND_DISPLAY
// only, which in the test container is the private kwin_wayland --virtual.
// KWin must run with KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 so it lets this plain
// client use the protocol (normally only a desktop file may).
// Usage: fake-input-key EVDEV_KEY [EVDEV_MODIFIER]   (default 57 (space), 29 (left ctrl))
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wayland-client.h>
#include "fake-input-client-protocol.h"

static struct org_kde_kwin_fake_input *fake_input;

static void on_global(void *data, struct wl_registry *registry, uint32_t name,
                      const char *interface, uint32_t version) {
    (void)data;
    if (strcmp(interface, org_kde_kwin_fake_input_interface.name) == 0) {
        fake_input = wl_registry_bind(registry, name, &org_kde_kwin_fake_input_interface,
                                      version < 5 ? version : 5);
    }
}

static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
    (void)data; (void)registry; (void)name;
}

static const struct wl_registry_listener registry_listener = {on_global, on_global_remove};

int main(int argc, char **argv) {
    unsigned key = argc > 1 ? (unsigned)atoi(argv[1]) : 57;
    unsigned modifier = argc > 2 ? (unsigned)atoi(argv[2]) : 29;
    struct wl_display *display = wl_display_connect(NULL);
    if (!display) { fprintf(stderr, "no wayland display\n"); return 1; }
    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &registry_listener, NULL);
    wl_display_roundtrip(display);
    if (!fake_input) { fprintf(stderr, "org_kde_kwin_fake_input not offered\n"); return 2; }
    org_kde_kwin_fake_input_authenticate(fake_input, "heem-glue-test", "test session key");
    if (modifier) org_kde_kwin_fake_input_keyboard_key(fake_input, modifier, 1);
    org_kde_kwin_fake_input_keyboard_key(fake_input, key, 1);
    org_kde_kwin_fake_input_keyboard_key(fake_input, key, 0);
    if (modifier) org_kde_kwin_fake_input_keyboard_key(fake_input, modifier, 0);
    wl_display_roundtrip(display);
    wl_display_disconnect(display);
    printf("pressed %u (+%u)\n", key, modifier);
    return 0;
}
