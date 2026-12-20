"""Run on the isolated --verify output directory using pypdf."""
import json,sys
from pathlib import Path
from pypdf import PdfReader

base = Path(sys.argv[1])
doc = PdfReader(base/'edited.pdf')
passed = []
def check(name, predicate):
    if not predicate:
        raise AssertionError(name)
    passed.append(name)
check('Engine verification completed', (base/'result.txt').read_text()=='Ok(())')
check('Reordered document has four pages', len(doc.pages)==4)
check('Second page rotated', doc.pages[1].rotation==90)
check('Two extracted pages', len(PdfReader(base/'extract.pdf').pages)==2)
text=doc.pages[0].extract_text()
check('Replaced text is embedded in page content', 'Rust edited' in text and 'Rust test 123' not in text)
annots=[a.get_object() for a in doc.pages[0]['/Annots']]
for name in ('Highlight','Underline','StrikeOut','Square','Circle','Text','Ink'):
    mark=next(a for a in annots if a['/Subtype']=='/'+name)
    check(name+' persisted with a note and appearance',mark['/Contents']=='Study note' and '/N' in mark['/AP'])
check('Highlight has quadrilateral geometry',len(annots[0]['/QuadPoints'])==8)
check('Ink has two points',len(annots[-1]['/InkList'][0])==4)
merged=PdfReader(base/'image.pdf')
check('Inserted two pages',len(merged.pages)==6)
check('Cropped page',abs(float(merged.pages[0].cropbox.width)-310)<1)
check('Embedded image',len(merged.pages[0].images)>0)
check('External change survived save conflict',(base/'conflict.pdf').read_bytes()==b'external change')
if (base/'fixtures').is_dir():
    for fixture,copy in [('signed','signed-copy'),('password','protected-copy')]:
        check(fixture+' saved byte-for-byte',(base/'fixtures'/f'{fixture}.pdf').read_bytes()==(base/f'{copy}.pdf').read_bytes())
print(json.dumps(dict(passed=len(passed),checks=passed),indent=2))

