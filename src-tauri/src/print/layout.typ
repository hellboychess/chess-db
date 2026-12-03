// Mise en page « livre » (reprise exacte de build_livre.py, version LaTeX validée) : A4, EB Garamond 10,5 pt,
// deux colonnes sans filet, coups groupés en gras, commentaires en alinéa, variantes en retrait, diagrammes.
// `figurinecb` (booléen) est défini par la ligne qui précède ce fichier.

#let figurinecb-chars = (K: "¢", Q: "£", R: "¦", B: "¥", N: "¤")
#let figurine-chars = (K: "♔", Q: "♕", R: "♖", B: "♗", N: "♘")

// Figurine d'une pièce (lettre anglaise K Q R B N).
#let fig(p) = if figurinecb {
  text(font: ("FigurineCB TimeSP", "FigurineCB AriesSP", "FigurineCB LetterSP"), figurinecb-chars.at(p))
} else {
  text(font: "DejaVu Sans", weight: "regular", figurine-chars.at(p))
}

// Pièces du diagramme : glyphes pleins, blancs cerclés de noir.
#let diag-glyphs = (k: "♚", q: "♛", r: "♜", b: "♝", n: "♞", p: "♟")

#let espace2 = [#" "#h(0.3em)]

// Bloc de coups : gras, 11,4/14,5 pt, drapeau à droite, 6 pt au-dessus et au-dessous.
#let coups(..m) = block(above: 6pt, below: 6pt, width: 100%, {
  set text(size: 11.4pt, weight: "bold")
  set par(justify: false, leading: 0.45em)
  m.pos().join(espace2)
})

// Commentaire : alinéa de 1,2 em en première ligne.
#let comm(c) = block(above: 0pt, below: 0pt, width: 100%, {
  // first-line-indent ne s'applique pas ici (contenu seul dans un bloc) : retrait explicite
  h(1.2em)
  c
})

// Variante : une ligne en retrait de 1,2 em, 2 pt au-dessus.
#let vari(..m) = block(above: 2pt, below: 0pt, width: 100%, inset: (left: 1.2em), m.pos().join(espace2))

// Diagramme centré : échiquier 8x8 de cases de 23 pt, sans coordonnées ni trait, légende en italique.
#let diag(fen, caption) = block(above: 6pt, below: 6pt, width: 100%, breakable: false, {
  let cells = ()
  let rank = 0
  for row in fen.split(" ").first().split("/") {
    let file = 0
    for ch in row.clusters() {
      if ch.match(regex("[1-8]")) != none {
        for _ in range(int(ch)) {
          cells.push((rank, file, none))
          file += 1
        }
      } else {
        cells.push((rank, file, ch))
        file += 1
      }
    }
    rank += 1
  }
  align(center, grid(
    columns: (23pt,) * 8,
    rows: 23pt,
    stroke: 0.4pt + black,
    ..cells.map(((r, f, p)) => grid.cell(
      fill: if calc.odd(r + f) { luma(190) } else { white },
      align: center + horizon,
      inset: 0pt,
      if p == none { [] } else {
        let white-piece = upper(p) == p
        text(
          font: "DejaVu Sans",
          size: 19pt,
          weight: "regular",
          fill: if white-piece { white } else { black },
          stroke: if white-piece { 0.5pt + black } else { none },
          diag-glyphs.at(lower(p)),
        )
      },
    )),
  ))
  v(4pt)
  align(center, text(size: 9pt, style: "italic", caption))
})

// Résultat : gras, grand.
#let resultat(r) = block(above: 6pt, below: 6pt, text(size: 12pt, weight: "bold", r))

// En-tête d'une partie dans un document de plusieurs parties (les parties se suivent sans saut de page).
#let entete(title, subtitle, notes) = block(above: 14pt, below: 6pt, width: 100%, breakable: false, {
  set par(justify: false)
  text(size: 13pt, weight: "bold", title)
  linebreak()
  text(size: 10.5pt, subtitle)
  if notes != "" { linebreak(); text(size: 9pt, style: "italic", notes) }
})

// Document : page de titre (sans en-tête) puis deux colonnes ; en-tête = numéro à gauche, titre courant au centre.
#let livre(lang: "fr", head: "", title: "", subtitle: "", notes: "", intro: "", body) = {
  set page(
    paper: "a4",
    margin: (top: 2.3cm, bottom: 2.4cm, left: 2cm, right: 2cm),
    columns: 2,
    header-ascent: 0.9cm,
    header: context {
      if counter(page).get().first() > 1 {
        grid(columns: (1fr, auto, 1fr), counter(page).display(), head, [])
      }
    },
  )
  set columns(gutter: 9mm)
  set text(font: ("EB Garamond", "Noto Sans Math", "DejaVu Sans"), size: 10.5pt, lang: lang, features: ("lnum",))
  set par(justify: true, leading: 0.55em, spacing: 0pt, first-line-indent: 0pt)
  place(top + center, scope: "parent", float: true, clearance: 10pt, {
    set par(justify: false)
    text(size: 20pt, weight: "bold", title)
    v(5pt)
    line(length: 55%, stroke: 0.8pt)
    v(1.8pt)
    line(length: 55%, stroke: 0.4pt)
    v(6pt)
    text(size: 12pt, subtitle)
    v(3pt)
    text(size: 9pt, style: "italic", notes)
  })
  if intro != "" { intro; parbreak() }
  body
}
