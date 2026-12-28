// Keep newlib's dirent layout, off_t and open flags out of the no_std reader.
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

void *folioink_books_open_dir(const char *path)
{
    return opendir(path);
}

int folioink_books_next(void *dir, char *dest, size_t size)
{
    if (!dir || !dest || size == 0) return -1;
    for (;;) {
        errno = 0;
        struct dirent *entry = readdir(dir);
        if (!entry) return errno ? -1 : 0;
        if (entry->d_type != DT_REG) continue;
        size_t n = strlen(entry->d_name);
        if (n >= size) continue; // Never return truncated UTF-8 or a different path.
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
    return open(path, create ? O_WRONLY | O_CREAT | O_TRUNC : O_RDONLY, 0666);
}

int folioink_books_seek(int fd, int offset, bool end)
{
    off_t pos = lseek(fd, offset, end ? SEEK_END : SEEK_SET);
    if (pos < 0 || pos > INT_MAX) return -1;
    return (int)pos;
}
