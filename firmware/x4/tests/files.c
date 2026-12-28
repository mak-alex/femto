#include <assert.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

extern void *folioink_books_open_dir(const char *);
extern int folioink_books_next(void *, char *, size_t, bool *);
extern void folioink_books_close_dir(void *);
extern int folioink_books_open(const char *, bool);
extern int folioink_books_size(int);
extern bool folioink_books_seek(int, int);

int main(void)
{
    const char *book = "books/Қазақша книга.txt";
    const char *name = strchr(book, '/') + 1;
    assert(mkdir("books", 0700) == 0);
    assert(mkdir("books/skip", 0700) == 0);
    int fd = folioink_books_open(book, true);
    assert(fd >= 0 && write(fd, "some text", 9) == 9 && close(fd) == 0);
    void *dir = folioink_books_open_dir("books");
    char dest[256];
    assert(dir);
    bool folder = false, found_file = false, found_dir = false;
    for (int i = 0; i < 2; ++i) {
        int n = folioink_books_next(dir, dest, sizeof dest, &folder);
        assert(n > 0);
        if (folder) {
            assert(n == 4 && !strcmp(dest, "skip"));
            found_dir = true;
        } else {
            assert(n == (int)strlen(name) && !strcmp(name, dest));
            found_file = true;
        }
    }
    assert(found_file && found_dir);
    assert(folioink_books_next(dir, dest, sizeof dest, &folder) == 0);
    folioink_books_close_dir(dir);
    dir = folioink_books_open_dir("books");
    assert(dir && folioink_books_next(dir, dest, 4, &folder) == -3);
    folioink_books_close_dir(dir);
    fd = folioink_books_open(book, false);
    assert(fd >= 0 && folioink_books_size(fd) == 9);
    assert(read(fd, dest, 4) == 4 && memcmp(dest, "some", 4) == 0);
    assert(folioink_books_seek(fd, 5) && folioink_books_size(fd) == 9);
    assert(read(fd, dest, sizeof dest) == 4 && memcmp(dest, "text", 4) == 0);
    assert(close(fd) == 0);
    assert(folioink_books_size(-1) == -1 && !folioink_books_seek(-1, 0));
    assert(unlink(book) == 0 && rmdir("books/skip") == 0 && rmdir("books") == 0);
    puts("X4 file ABI passed");
}
