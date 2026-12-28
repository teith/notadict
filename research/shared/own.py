"""A folder of links to the finished dictionaries of two folders, so that a download that goes on changes nothing.

own.py <from> <to> <most MB> <folder> [<folder> ...]
"""
import os, sys

src, out, most, folders = sys.argv[1], sys.argv[2], int(sys.argv[3]) << 20, sys.argv[4:]
SKIP = (".mdd", ".zip", ".wav", ".mp3", ".ogg", ".spx", ".jpg", ".jpeg", ".png", ".gif", ".svg", ".pdf", ".exe", ".rar", ".7z", ".apk", ".mega", ".part", ".crdownload", ".ds_store")
made = left = big = 0
for folder in folders:
    for at, _, names in os.walk(os.path.join(src, folder)):
        for name in names:
            path = os.path.join(at, name)
            if ".getxfer" in name or name.lower().endswith(SKIP):
                left += 1
                continue
            size = os.path.getsize(path)
            if not 0 < size <= most:
                big += 1
                print("left out:", os.path.relpath(path, src), size >> 20, "MB")
                continue
            to = os.path.join(out, os.path.relpath(path, src))
            os.makedirs(os.path.dirname(to), exist_ok=True)
            if not os.path.lexists(to):
                os.symlink(path, to)
                made += 1
print(f"{made} links made, {left} other files, {big} too large or empty")
