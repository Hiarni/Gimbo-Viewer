"""Release text from CHANGELOG.md and CHANGELOG.en.md; fails when German and English differ.

  python scripts/release-notes.py <version> <out.md> [<repository URL>]
"""
import re
import sys

ROOT = __file__.replace("\\", "/").rsplit("/", 2)[0]
FLAG_DE = "<img src='https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg' width='18' alt='DE'>"
FLAG_GB = "<img src='https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg' width='18' alt='GB'>"

INSTALL_DE = ("**Installation:** `Gimbo-Viewer-Setup-v….exe` starten (für dein Konto, ohne Administratorrechte, auf Wunsch mit „Öffnen mit“) "
              "oder die ZIP entpacken und `GimboViewer.exe` starten.")
INSTALL_EN = ("**Install:** run `Gimbo-Viewer-Setup-v….exe` (for your account, no administrator rights, optionally in \"Open with\") "
              "or unzip the ZIP and run `GimboViewer.exe`.")


def section(path, version, badges):
    text = open(f"{ROOT}/{path}", encoding="utf-8").read()
    m = re.search(rf"^## {re.escape(version)}\n(.*?)(?=^## |\Z)", text, re.S | re.M)
    if not m:
        sys.exit(f"{version} is missing in {path}")
    body = m.group(1)
    head = body.split("<details>")[0]
    points = [line[2:] for line in head.splitlines() if line.startswith("- ")]
    fixes = re.search(r"<details>.*?</details>", body, re.S)
    block = fixes.group(0).replace('src="docs/badges/', f'src="{badges}') if fixes else ""
    return points, block


def main():
    version, out = sys.argv[1], sys.argv[2]
    repo = sys.argv[3] if len(sys.argv) > 3 else "https://github.com/Hiarni/Gimbo-Viewer"
    badges = f"{repo}/raw/main/docs/badges/"
    de, de_fix = section("CHANGELOG.md", version, badges)
    en, en_fix = section("CHANGELOG.en.md", version, badges)
    if not de or len(de) != len(en):
        sys.exit(f"main points of {version}: {len(de)} German, {len(en)} English")
    if de_fix.count("\n| <") != en_fix.count("\n| <"):
        sys.exit(f"fix rows of {version} differ between German and English")
    blob = f"{repo}/blob/main"
    lines = [f"### {FLAG_DE} Deutsch", ""]
    lines += [f"* {p}" for p in de] + [""]
    lines += [de_fix, ""] if de_fix else []
    lines += [INSTALL_DE, "", f"### {FLAG_GB} English", ""]
    lines += [f"* {p}" for p in en] + [""]
    lines += [en_fix, ""] if en_fix else []
    lines += [INSTALL_EN, "", "---", ""]
    lines.append(f"{FLAG_DE} [Einrichtung]({blob}/README.md) · [Alle Änderungen]({blob}/CHANGELOG.md) &nbsp;·&nbsp; "
                 f"{FLAG_GB} [Setup]({blob}/README.en.md) · [Changelog]({blob}/CHANGELOG.en.md)")
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    print(f"{version}: {len(de)} main points, {de_fix.count(chr(10) + '| <')} fixes per language")


if __name__ == "__main__":
    main()
