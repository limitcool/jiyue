#include "JiyueFfiKeepAlive.h"
#include <stdint.h>

extern void jiyue_vault_open(void);
extern void jiyue_vault_close(void);
extern void jiyue_vault_list_notes(void);
extern void jiyue_vault_get_note(void);
extern void jiyue_vault_save_note(void);
extern void jiyue_vault_create_note(void);
extern void jiyue_vault_delete_note(void);
extern void jiyue_vault_rename_note(void);
extern void jiyue_vault_resolve_link(void);
extern void jiyue_vault_reload(void);
extern void jiyue_vault_search(void);
extern void jiyue_vault_graph(void);
extern void jiyue_daily_get_or_create(void);
extern void jiyue_daily_append(void);
extern void jiyue_inbox_summary(void);
extern void jiyue_inbox_append(void);
extern void jiyue_inbox_toggle_todo(void);
extern void jiyue_inbox_delete_entry(void);
extern void jiyue_inbox_import_file(void);
extern void jiyue_sync_test(void);
extern void jiyue_sync_execute(void);
extern void jiyue_sync_run_path(void);
extern void jiyue_enc_encrypt(void);
extern void jiyue_enc_decrypt(void);
extern void jiyue_string_free(void);

__attribute__((used, visibility("default")))
const void * const kJiyueFfiSymbols[] = {
    (const void *)&jiyue_vault_open,
    (const void *)&jiyue_vault_close,
    (const void *)&jiyue_vault_list_notes,
    (const void *)&jiyue_vault_get_note,
    (const void *)&jiyue_vault_save_note,
    (const void *)&jiyue_vault_create_note,
    (const void *)&jiyue_vault_delete_note,
    (const void *)&jiyue_vault_rename_note,
    (const void *)&jiyue_vault_resolve_link,
    (const void *)&jiyue_vault_reload,
    (const void *)&jiyue_vault_search,
    (const void *)&jiyue_vault_graph,
    (const void *)&jiyue_daily_get_or_create,
    (const void *)&jiyue_daily_append,
    (const void *)&jiyue_inbox_summary,
    (const void *)&jiyue_inbox_append,
    (const void *)&jiyue_inbox_toggle_todo,
    (const void *)&jiyue_inbox_delete_entry,
    (const void *)&jiyue_inbox_import_file,
    (const void *)&jiyue_sync_test,
    (const void *)&jiyue_sync_execute,
    (const void *)&jiyue_sync_run_path,
    (const void *)&jiyue_enc_encrypt,
    (const void *)&jiyue_enc_decrypt,
    (const void *)&jiyue_string_free,
};

__attribute__((used, visibility("default")))
int jiyue_ffi_keep_alive(void) {
    const void * const * volatile table = kJiyueFfiSymbols;
    const int total = (int)(sizeof(kJiyueFfiSymbols) / sizeof(kJiyueFfiSymbols[0]));
    uintptr_t acc = 0;
    for (int i = 0; i < total; ++i) {
        const void * volatile ptr = table[i];
        acc ^= (uintptr_t)ptr;
    }
    return acc != 0 ? total : 0;
}
