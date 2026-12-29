#ifndef BRUH_LINK_H
#define BRUH_LINK_H
// The door of crates/link for the phone. What goes in and out is described in src/ffi.rs.
char * _Nonnull bruh_link(const char * _Nonnull ask);
void bruh_link_free(char * _Nullable text);
void bruh_link_hear(void (* _Nullable hear)(const char * _Nonnull news));
#endif
