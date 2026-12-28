// Keep newlib's dirent layout, off_t and open flags out of the no_std reader.
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#ifdef ESP_PLATFORM
#include "esp_log.h"
#endif

// Keep the initial totals until the panel is ready and USB has reconnected.
// Later scans report immediately. No paths or file contents enter this log.
typedef struct {
    uint32_t txt, fb2, epub, opub, fb2zip, zip, xtc, other, hidden, cut, listed;
} scan_stats_t;
#ifdef ESP_PLATFORM
static scan_stats_t latest;
static bool panel_ready, have_stats;

static void report_scan(void)
{
    ESP_LOGI("x4-books", "listed=%u TXT=%u FB2=%u EPUB=%u OPUB=%u FB2.ZIP=%u ZIP=%u XTC=%u other=%u hidden=%u cut=%u",
             (unsigned)latest.listed, (unsigned)latest.txt, (unsigned)latest.fb2, (unsigned)latest.epub,
             (unsigned)latest.opub,
             (unsigned)latest.fb2zip, (unsigned)latest.zip, (unsigned)latest.xtc,
             (unsigned)latest.other,
             (unsigned)latest.hidden, (unsigned)latest.cut);
}

void folioink_books_first_frame(void)
{
    panel_ready = true;
    if (have_stats) report_scan();
}

void folioink_books_report(const scan_stats_t *counts)
{
    latest = *counts;
    have_stats = true;
    if (panel_ready) report_scan();
}

#else
// Parallel host tests do not have a serial monitor.
void folioink_books_report(const scan_stats_t *counts) { (void)counts; }
#endif

#ifndef ESP_PLATFORM
#include <sys/stat.h>
// A FAT volume has no symlinks. Reject them in all components of host fixtures.
static bool allowed(const char *path)
{
    char copy[256];
    if (strlen(path) >= sizeof copy) return false;
    strcpy(copy, path);
    for (char *p = copy; ; ++p) {
        if (*p && *p != '/') continue;
        char end = *p;
        *p = 0;
        struct stat st;
        if (lstat(copy, &st) == 0 && S_ISLNK(st.st_mode)) return false;
        if (!end) return true;
        *p = end;
    }
}
#else
#include <sys/stat.h>
static bool allowed(const char *path) { (void)path; return true; }
#endif

void folioink_books_mkdir(const char *path)
{
    if (allowed(path)) mkdir(path, 0755);
}

void *folioink_books_open_dir(const char *path)
{
    return allowed(path) ? opendir(path) : NULL;
}

int folioink_books_next(void *dir, char *dest, size_t size, bool *folder)
{
    if (!dir || !dest || !folder || size == 0) return -1;
    for (;;) {
        errno = 0;
        struct dirent *entry = readdir(dir);
        if (!entry) return errno ? -1 : 0;
        if (!strcmp(entry->d_name, ".") || !strcmp(entry->d_name, "..")) continue;
        if (entry->d_type != DT_DIR && entry->d_type != DT_REG) return -2;
        *folder = entry->d_type == DT_DIR;
        size_t n = strlen(entry->d_name);
        if (n >= size) return -3; // Never return truncated UTF-8 or a different path.
        memcpy(dest, entry->d_name, n + 1);
        return (int)n;
    }
}

void folioink_books_close_dir(void *dir)
{
    if (dir) closedir(dir);
}

int folioink_books_open(const char *path, bool create)
{
    if (!allowed(path)) return -1;
    int flags = create ? O_WRONLY | O_CREAT | O_TRUNC : O_RDONLY;
#if !defined(ESP_PLATFORM) && defined(O_NOFOLLOW)
    flags |= O_NOFOLLOW;
#endif
    return open(path, flags, 0666);
}

// No book paths, titles, offsets or text ever go to the monitor.
void folioink_books_event(unsigned event, unsigned kind)
{
#ifdef ESP_PLATFORM
    static const char *const formats[] = { "TXT", "FB2", "EPUB", "OPUB", "FB2.ZIP" };
    static const char *const actions[] = { "opening", "opened", "failed", "page", "cache hit", "decoding" };
    if (kind < sizeof formats / sizeof *formats && event < sizeof actions / sizeof *actions)
        ESP_LOGI("x4-books", "%s %s", formats[kind], actions[event]);
#else
    (void)event;
    (void)kind;
#endif
}

uint64_t folioink_books_stamp(const char *path)
{
    struct stat st;
    return allowed(path) && stat(path, &st) == 0 ? (uint64_t)st.st_mtime : 0;
}

int folioink_books_cache(const char *path, bool reset)
{
    if (!allowed(path)) return -1;
    int flags = O_RDWR | O_CREAT;
    if (reset) flags |= O_TRUNC;
#if !defined(ESP_PLATFORM) && defined(O_NOFOLLOW)
    flags |= O_NOFOLLOW;
#endif
    return open(path, flags, 0600);
}

// IDF's FAT adapter exposes the size from the open file's metadata. SEEK_END
// would instead walk the cluster chain of the entire book, even on a cache hit.
int folioink_books_size(int fd)
{
    struct stat st;
    if (fstat(fd, &st) != 0 || st.st_size < 0 || st.st_size > INT_MAX) return -1;
    return (int)st.st_size;
}

bool folioink_books_seek(int fd, int offset)
{
    return offset >= 0 && lseek(fd, offset, SEEK_SET) == offset;
}
