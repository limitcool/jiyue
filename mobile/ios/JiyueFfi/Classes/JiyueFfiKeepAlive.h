#ifndef JIYUE_FFI_KEEP_ALIVE_H
#define JIYUE_FFI_KEEP_ALIVE_H

#ifdef __cplusplus
extern "C" {
#endif

/** References every exported Rust `jiyue_*` C symbol so Xcode never dead-strips them. */
int jiyue_ffi_keep_alive(void);

#ifdef __cplusplus
}
#endif

#endif /* JIYUE_FFI_KEEP_ALIVE_H */
