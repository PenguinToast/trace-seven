"""Read a publisher's archived NetrunnerDB description using only local files."""

import argparse
from html.parser import HTMLParser
import json
from pathlib import Path
import re


class DescriptionReader(HTMLParser):
    paragraphs = {"p", "div", "blockquote", "h1", "h2", "h3", "h4", "ul", "ol", "pre"}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.parts = []

    def handle_starttag(self, tag, attrs):
        if tag in self.paragraphs:
            self.parts.append("\n\n")
        elif tag == "br":
            self.parts.append("\n")
        elif tag == "li":
            self.parts.append("\n• ")
        elif tag == "img":
            label = dict(attrs).get("alt")
            if label:
                self.parts.append(f" [{label}] ")

    def handle_endtag(self, tag):
        if tag in self.paragraphs:
            self.parts.append("\n\n")

    def handle_data(self, data):
        self.parts.append(re.sub(r"\s+", " ", data))

    def plain_text(self):
        lines = [line.strip() for line in "".join(self.parts).splitlines()]
        return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("deck_id", type=int, help="numeric NetrunnerDB decklist ID")
    deck_id = parser.parse_args().deck_id
    path = Path(__file__).parent / "raw" / f"{deck_id}.json"
    if not path.is_file():
        parser.error(f"Decklist {deck_id} is outside this collection.")
    deck = json.loads(path.read_text(encoding="utf-8"))["data"][0]
    reader = DescriptionReader()
    reader.feed(deck["description"] or "")
    reader.close()
    print(f"{deck['name']}\nPublished by {deck['user_name']}\n")
    print(reader.plain_text())


if __name__ == "__main__":
    main()
