"""Traduction des noms d'ouvertures lichess : export pour traduire, puis reprise.

    python -I nomenclature.py export <fichier.csv>   # écrit le fichier à traduire
    python -I nomenclature.py import <fichier.csv>   # reporte les traductions dans lichess_fr.tsv

Le fichier CSV (séparateur « ; », UTF-8 avec BOM) s'ouvre directement dans Excel.
Une ligne par nom lichess distinct, triés par ordre alphabétique (les variantes d'une
même ouverture se suivent). Seule la colonne « Traduction » est relue : une case vide
laisse le nom en anglais. Les traductions déjà présentes dans lichess_fr.tsv sont
reprises à l'export. Les colonnes ECO et Coups (notation française, ligne la plus
courte portant ce nom) servent seulement de repère.
Nécessite python-chess (notation française des coups).
"""
import csv
import pathlib
import sys

import chess

HERE = pathlib.Path(__file__).resolve().parent
NAME, TRANSLATION = "Nom lichess", "Traduction"
COLUMNS = [NAME, TRANSLATION, "ECO", "Coups", "Lignes"]
FR_PIECES = str.maketrans({"N": "C", "B": "F", "R": "T", "Q": "D", "K": "R"})


def read_tsv(name):
    with open(HERE / name, encoding="utf-8", newline="") as f:
        return [line.rstrip("\n").split("\t") for line in f][1:]


def french_moves(moves):
    board = chess.Board()
    out = []
    for tok in moves.split():
        if tok.endswith("."):
            continue
        move = board.parse_san(tok)
        san = board.san(move)
        if san[0] in "NBRQK":
            san = san[0].translate(FR_PIECES) + san[1:]
        if "=" in san:
            san = san[: san.index("=") + 1] + san[san.index("=") + 1 :].translate(FR_PIECES)
        out.append(f"{board.fullmove_number}.{san}" if board.turn else san)
        board.push(move)
    return " ".join(out)


def export(path):
    known = {en: fr for en, fr in read_tsv("lichess_fr.tsv")}
    names = {}
    for eco, name, moves in read_tsv("lichess.tsv"):
        e = names.setdefault(name, {"eco": [], "moves": moves, "count": 0})
        if eco not in e["eco"]:
            e["eco"].append(eco)
        if len(moves.split()) < len(e["moves"].split()):
            e["moves"] = moves
        e["count"] += 1
    with open(path, "w", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f, delimiter=";")
        w.writerow(COLUMNS)
        for name in sorted(names, key=str.casefold):
            e = names[name]
            w.writerow([name, known.get(name, ""), " ".join(e["eco"]), french_moves(e["moves"]), e["count"]])
    print(f"{len(names)} noms écrits dans {path} ({sum(1 for n in names if known.get(n))} déjà traduits)")


def import_(path):
    with open(path, encoding="utf-8-sig", newline="") as f:
        sample = f.read(4096)
        f.seek(0)
        delim = ";" if sample.count(";") >= sample.count(",") else ","
        rows = list(csv.DictReader(f, delimiter=delim))
    names = {name for _, name, _ in read_tsv("lichess.tsv")}
    old = {en: fr for en, fr in read_tsv("lichess_fr.tsv")}
    new, problems = {}, []
    for r in rows:
        en = (r.get(NAME) or "").strip()
        fr = " ".join((r.get(TRANSLATION) or "").split())
        if not fr:
            continue
        if en not in names:
            problems.append(f"nom lichess inconnu (colonne modifiée ?) : {en}")
            continue
        new[en] = fr
    with open(HERE / "lichess_fr.tsv", "w", encoding="utf-8", newline="\n") as f:
        f.write("en\tfr\n")
        for en in sorted(new, key=str.casefold):
            f.write(f"{en}\t{new[en]}\n")
    added = sum(1 for en in new if en not in old)
    changed = sum(1 for en in new if en in old and old[en] != new[en])
    removed = sum(1 for en in old if en not in new)
    print(f"{len(new)} noms traduits sur {len(names)} : {added} nouveaux, {changed} modifiés, {removed} retirés.")
    if problems:
        print("Lignes ignorées :\n" + "\n".join(problems))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    if len(sys.argv) != 3 or sys.argv[1] not in ("export", "import"):
        sys.exit(__doc__)
    (export if sys.argv[1] == "export" else import_)(sys.argv[2])
