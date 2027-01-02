"""Lines of a file, packed or not, with "ss" for "ß": to the web "Schloß" and "Schloss" are one word, and whatever is compared with it has to
have them so too."""
import gzip


def lines(path):
    with (gzip.open if str(path).endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as f:
        for line in f:
            yield line.replace("ß", "ss")
