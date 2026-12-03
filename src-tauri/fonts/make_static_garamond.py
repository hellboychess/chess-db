# One-off: static EB Garamond Print (Regular/Italic/Bold) for the DOCX from the variable fonts.
# Run from repo root in a throwaway venv: pip install fonttools; python src-tauri/fonts/make_static_garamond.py
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
FAM="EB Garamond Print"
src="src-tauri/fonts/"
for f,w,style,out in [("EBGaramond.ttf",400,"Regular","EBGaramondPrint-Regular.ttf"),
                      ("EBGaramond-Italic.ttf",400,"Italic","EBGaramondPrint-Italic.ttf"),
                      ("EBGaramond.ttf",700,"Bold","EBGaramondPrint-Bold.ttf")]:
    ft=TTFont(src+f)
    ft=instancer.instantiateVariableFont(ft,{"wght":w})
    n=ft["name"]
    ps=FAM.replace(" ","")+"-"+style
    for pid,eid,lid in [(3,1,0x409),(1,0,0)]:
        n.setName(FAM,1,pid,eid,lid)
        n.setName(style,2,pid,eid,lid)
        n.setName(FAM+" "+style,4,pid,eid,lid)
        n.setName(ps,6,pid,eid,lid)
        n.setName(FAM+" "+style+";static",3,pid,eid,lid)
    n.removeNames(nameID=16); n.removeNames(nameID=17)
    n.names=[x for x in n.names if x.nameID not in (25,)]
    os2=ft["OS/2"]
    sel=os2.fsSelection & ~0b1100001
    if style=="Bold": sel|=0x20; ft["head"].macStyle=1; os2.usWeightClass=700
    elif style=="Italic": sel|=0x1; ft["head"].macStyle=2; os2.usWeightClass=400
    else: sel|=0x40; ft["head"].macStyle=0; os2.usWeightClass=400
    os2.fsSelection=sel
    ft.save(src+out)
    print(out)
