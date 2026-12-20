package com.lumenpdf.reader;

import android.graphics.*;
import java.io.*;
import java.util.*;
import com.tom_roush.pdfbox.contentstream.operator.Operator;
import com.tom_roush.pdfbox.cos.*;
import com.tom_roush.pdfbox.pdfparser.PDFStreamParser;
import com.tom_roush.pdfbox.pdfwriter.ContentStreamWriter;
import com.tom_roush.pdfbox.pdmodel.*;
import com.tom_roush.pdfbox.pdmodel.common.*;
import com.tom_roush.pdfbox.pdmodel.font.*;
import com.tom_roush.pdfbox.pdmodel.graphics.image.*;
import com.tom_roush.pdfbox.pdmodel.graphics.state.PDTextState;
import com.tom_roush.pdfbox.text.*;
import com.tom_roush.pdfbox.util.Matrix;

// Track direct horizontal text runs by page operator index. Shared forms and
// complex transforms are excluded so an edit cannot modify another occurrence.
final class TextEdit extends PDFTextStripper {
    static final class Run {
        final int op;
        final StringBuilder value=new StringBuilder();
        float x=Float.MAX_VALUE,end,base,em,advance;
        int color=Color.BLACK;
        String fontKey="",fontName="";
        boolean usable=true;
        Run(int op){this.op=op;}
    }
    int depth,index;
    final IdentityHashMap<PDFont,String> fonts=new IdentityHashMap<>();
    final HashMap<String,Map<Integer,byte[]>> glyphs=new HashMap<>();
    boolean collect;
    String key(PDFont font)throws IOException{
        if(font==null)return "";
        if(!fonts.containsKey(font)){
            fonts.put(font,"");
            for(COSName name:getResources().getFontNames()){
                PDFont source=getResources().getFont(name);
                if(source!=null&&source.getCOSObject()==font.getCOSObject()){fonts.put(font,name.getName());break;}
            }
        }
        return fonts.get(font);
    }
    // Remember verified code units from this page, including custom subset encodings.
    @Override protected void showText(byte[] bytes)throws IOException{
        if(collect&&depth==1&&current!=null&&!current.fontKey.isEmpty()){
            PDFont font=getGraphicsState().getTextState().getFont();
            Map<Integer,byte[]> map=glyphs.computeIfAbsent(current.fontKey,k->new HashMap<>());
            ByteArrayInputStream input=new ByteArrayInputStream(bytes);
            while(input.available()>0){
                int start=bytes.length-input.available(),code=font.readCode(input);
                int end=bytes.length-input.available();if(end<=start)break;
                String s=font.toUnicode(code);
                if(s!=null&&s.codePointCount(0,s.length())==1)map.putIfAbsent(s.codePointAt(0),Arrays.copyOfRange(bytes,start,end));
            }
        }
        super.showText(bytes);
    }
    Run current;
    final ArrayList<Run> runs=new ArrayList<>();
    TextEdit()throws IOException{}
    @Override protected void processOperator(Operator op,List<COSBase> args)throws IOException{
        boolean outer=depth++==0;
        try{
            if(!outer){super.processOperator(op,args);return;}
            int id=index++;
            Matrix start=getTextMatrix();
            if(start==null||!("Tj".equals(op.getName())||"TJ".equals(op.getName()))){
                super.processOperator(op,args);return;
            }
            start=start.clone();
            PDTextState ts=getGraphicsState().getTextState();
            float size=ts.getFontSize()*ts.getHorizontalScaling()/100f*start.getScaleX();
            current=new Run(id);
            if(ts.getFont()!=null){
                try{current.fontKey=key(ts.getFont());}catch(Exception ignored){}
                String name=ts.getFont().getName();if(name!=null)current.fontName=name;
            }
            try{current.color=0xff000000|getGraphicsState().getNonStrokingColor().toRGB();}catch(Exception ignored){}
            super.processOperator(op,args);
            if(current.usable&&current.value.length()>0&&size>.001f&&Math.abs(start.getShearY())<.001f&&getTextMatrix()!=null){
                current.advance=-1000f*(getTextMatrix().getTranslateX()-start.getTranslateX())/size;
                runs.add(current);
            }
        }finally{if(outer)current=null;depth--;}
    }
    @Override protected void processTextPosition(TextPosition p){
        if(current==null)return;
        if(p.getDir()!=0||p.getUnicode()==null||p.getFont().isVertical()){current.usable=false;return;}
        float x=p.getXDirAdj(),y=p.getYDirAdj(),size=p.getYScale();
        if(current.value.length()>0){
            if(Math.abs(y-current.base)>1f||x<current.x-1||x-current.end>size*1.8f)current.usable=false;
            if(x-current.end>size*.17f)current.value.append(' ');
        }
        current.x=Math.min(current.x,x);current.end=Math.max(current.end,x+p.getWidthDirAdj());
        current.base=y;current.em=Math.max(current.em,size);current.value.append(p.getUnicode());
    }
    static Mark target(Book b,Mark point)throws IOException{
        try(PDDocument doc=b.load()){
            PDPage page=doc.getPage(point.page);
            if(page.getRotation()!=0)return null;
            PDRectangle box=page.getCropBox();float w=box.getWidth(),h=box.getHeight();
            float x=point.x(0)*w,y=point.y(0)*h;
            TextEdit scan=new TextEdit();scan.setStartPage(point.page+1);scan.setEndPage(point.page+1);scan.getText(doc);
            Run hit=null;float best=Float.MAX_VALUE;
            for(Run r:scan.runs){
                if(r.em<=0||x<r.x-3||x>r.end+3||y<r.base-r.em||y>r.base+r.em*.26f)continue;
                float distance=Math.abs(y-r.base+r.em*.35f);
                if(distance<best){hit=r;best=distance;}
            }
            if(hit==null)return null;
            ArrayList<Run> row=new ArrayList<>();
            for(Run r:scan.runs)if(Math.abs(r.base-hit.base)<1&&Math.abs(r.em-hit.em)<1&&r.color==hit.color&&r.fontKey.equals(hit.fontKey))row.add(r);
            row.sort(Comparator.comparingDouble(v->v.x));
            int first=row.indexOf(hit),last=first;
            while(first>0&&row.get(first).x-row.get(first-1).end<hit.em*.9f)first--;
            while(last+1<row.size()&&row.get(last+1).x-row.get(last).end<hit.em*.9f)last++;
            Mark m=new Mark(point.page,Mark.TEXT,hit.color);
            float l=row.get(first).x,right=l;
            StringBuilder text=new StringBuilder(),ops=new StringBuilder();
            for(int i=first;i<=last;i++){
                Run r=row.get(i);
                if(r.x-right>hit.em*.15f)text.append(' ');
                text.append(r.value);right=Math.max(right,r.end);
                ops.append(r.op).append(':').append(r.advance).append(';');
            }
            if(text.toString().trim().isEmpty()||text.length()>1500)return null;
            m.text=text.toString();m.ops=ops.toString();m.unit=hit.em/w;m.pageWidth=w;
            m.fontKey=hit.fontKey;m.fontName=hit.fontName;
            String font=hit.fontName.toLowerCase(Locale.ROOT);
            m.family=m.fontKey.isEmpty()?1:4;
            m.style=m.originalStyle=(font.contains("bold")||font.contains("black")?1:0)|(font.contains("italic")||font.contains("oblique")?2:0);
            m.add(l/w,hit.base/h);m.add((l-.5f)/w,(hit.base-hit.em*.88f)/h);m.add((right+.5f)/w,(hit.base+hit.em*.28f)/h);
            return m;
        }
    }
    static void rewrite(PDDocument doc,List<Mark> edits)throws IOException{
        Map<Integer,Map<Integer,Float>> byPage=new HashMap<>();
        for(Mark m:edits)if(m.type==Mark.TEXT&&!m.ops.isEmpty()){
            Map<Integer,Float> ops=byPage.computeIfAbsent(m.page,key->new HashMap<>());
            for(String token:m.ops.split(";")){
                String[] parts=token.split(":");ops.put(Integer.parseInt(parts[0]),Float.parseFloat(parts[1]));
            }
        }
        for(Map.Entry<Integer,Map<Integer,Float>> e:byPage.entrySet()){
            PDPage page=doc.getPage(e.getKey());
            PDFStreamParser parser=new PDFStreamParser(page);parser.parse();
            List<Object> tokens=parser.getTokens();
            int id=0,done=0;
            for(int i=0;i<tokens.size();i++){
                if(!(tokens.get(i) instanceof Operator))continue;
                Float advance=e.getValue().get(id++);if(advance==null)continue;
                String name=((Operator)tokens.get(i)).getName();
                if(i==0||!("Tj".equals(name)||"TJ".equals(name)))throw new IOException("Unsupported text layout");
                // Keep the following glyphs at the original position without retaining the replaced text.
                COSArray spacing=new COSArray();spacing.add(new COSFloat(advance));
                tokens.set(i-1,spacing);tokens.set(i,Operator.getOperator("TJ"));done++;
            }
            if(done!=e.getValue().size())throw new IOException("Text layout changed");
            PDStream stream=new PDStream(doc);
            try(OutputStream out=stream.createOutputStream(COSName.FLATE_DECODE)){new ContentStreamWriter(out).writeTokens(tokens);}
            page.setContents(stream);
        }
    }
    static final class Writer {
        final Book b;final PDDocument doc;
        PDType0Font unicode;
        final Map<Integer,Map<String,Map<Integer,byte[]>>> pages=new HashMap<>();
        Writer(Book b,PDDocument doc,List<Mark> edits){
            this.b=b;this.doc=doc;
            for(Mark m:edits)if(m.type==Mark.TEXT&&m.family==4&&!pages.containsKey(m.page)){
                try{
                    TextEdit scan=new TextEdit();scan.collect=true;
                    scan.setStartPage(m.page+1);scan.setEndPage(m.page+1);scan.getText(doc);
                    pages.put(m.page,scan.glyphs);
                }catch(Exception ignored){pages.put(m.page,Collections.emptyMap());}
            }
        }
        static PDFont standard(int family,int style){
            PDType1Font[][] variants={
                {PDType1Font.HELVETICA,PDType1Font.HELVETICA_BOLD,PDType1Font.HELVETICA_OBLIQUE,PDType1Font.HELVETICA_BOLD_OBLIQUE},
                {PDType1Font.TIMES_ROMAN,PDType1Font.TIMES_BOLD,PDType1Font.TIMES_ITALIC,PDType1Font.TIMES_BOLD_ITALIC},
                {PDType1Font.COURIER,PDType1Font.COURIER_BOLD,PDType1Font.COURIER_OBLIQUE,PDType1Font.COURIER_BOLD_OBLIQUE}
            };
            return variants[Math.max(0,Math.min(2,family-1))][style&3];
        }
        byte[] original(Mark m,PDFont font)throws IOException{
            Map<Integer,byte[]> known=pages.get(m.page).getOrDefault(m.fontKey,Collections.emptyMap());
            ByteArrayOutputStream out=new ByteArrayOutputStream();
            for(int i=0;i<m.text.length();){
                int cp=m.text.codePointAt(i);i+=Character.charCount(cp);
                byte[] glyph=known.get(cp);
                if(glyph==null){
                    String value=new String(Character.toChars(cp));
                    glyph=font.encode(value);
                    ByteArrayInputStream in=new ByteArrayInputStream(glyph);
                    if(!value.equals(font.toUnicode(font.readCode(in)))||in.available()!=0)throw new IOException("Missing glyph");
                }
                out.write(glyph);
            }
            return out.toByteArray();
        }
        PDFont fallback()throws IOException{
            if(unicode==null)try(InputStream in=b.context.getAssets().open("com/tom_roush/pdfbox/resources/ttf/LiberationSans-Regular.ttf")){
                unicode=PDType0Font.load(doc,in);
            }
            return unicode;
        }
        void draw(PDPageContentStream s,Mark m,float w,float h)throws IOException{
            float x=m.x(0)*w,y=m.y(0)*h;
            if(m.type==Mark.IMAGE){
                File file=b.imageFile(m.asset);
                PDImageXObject pic;
                if(m.asset.endsWith(".jpg")&&m.crop.width()==1f&&m.crop.height()==1f){
                    try(InputStream in=new FileInputStream(file)){pic=JPEGFactory.createFromStream(doc,in);}
                }else{
                    Bitmap bitmap=BitmapFactory.decodeFile(file.getPath());
                    if(bitmap==null)throw new IOException("Missing image");
                    Rect area=m.cropPixels(bitmap);
                    Bitmap cropped=Bitmap.createBitmap(bitmap,area.left,area.top,area.width(),area.height());
                    if(cropped!=bitmap)bitmap.recycle();
                    try{pic=m.asset.endsWith(".jpg")?JPEGFactory.createFromImage(doc,cropped):LosslessFactory.createFromImage(doc,cropped);}finally{cropped.recycle();}
                }
                s.drawImage(pic,new Matrix(m.x(1)*w-x,0,0,y-m.y(1)*h,x,m.y(1)*h));return;
            }
            if(m.text.isEmpty())return;
            float size=m.textSize()*w,length=0;
            PDFont font=null;byte[] encoded=null;
            if(m.family==4&&m.originalStyle==(m.style&3)){
                try{
                    font=doc.getPage(m.page).getResources().getFont(COSName.getPDFName(m.fontKey));
                    encoded=original(m,font);
                    ByteArrayInputStream in=new ByteArrayInputStream(encoded);
                    while(in.available()>0)length+=font.getWidth(font.readCode(in))/1000f*size;
                }catch(Exception ex){font=null;encoded=null;}
            }
            if(encoded==null){
                int family=m.family;
                if(family==4)family=m.face().equals(Typeface.create("serif",m.style&3))?2:
                    m.face().equals(Typeface.create("monospace",m.style&3))?3:1;
                font=family==0&&(m.style&3)==0?fallback():standard(family,m.style);
            }
            try{
                if(encoded==null)try{length=font.getStringWidth(m.text)/1000f*size;}
                catch(IllegalArgumentException ex){
                    if((m.style&3)!=0)throw ex;
                    font=fallback();length=font.getStringWidth(m.text)/1000f*size;
                }
            }catch(IllegalArgumentException unsupported){
                // Let Android shape scripts outside the embedded font instead of losing glyphs.
                Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);p.setColor(m.color);p.setTypeface(m.face());p.setUnderlineText((m.style&4)!=0);p.setTextSize(72);
                float span=p.measureText(m.text);float factor=Math.min(1,4094/Math.max(span,1));p.setTextSize(72*factor);
                Bitmap bitmap=Bitmap.createBitmap(Math.max(2,(int)Math.ceil(span*factor)+2),110,Bitmap.Config.ARGB_8888);
                new Canvas(bitmap).drawText(m.text,0,80,p);
                float k=size/p.getTextSize();
                try{s.drawImage(LosslessFactory.createFromImage(doc,bitmap),new Matrix(bitmap.getWidth()*k,0,0,-110*k,x,y+30*k));}
                finally{bitmap.recycle();}
                return;
            }
            s.setNonStrokingColor(Color.red(m.color)/255f,Color.green(m.color)/255f,Color.blue(m.color)/255f);
            s.beginText();s.setFont(font,size);
            float scale=Math.min(1,(w-x)/Math.max(.001f,length));
            s.setTextMatrix(new Matrix(scale,0,0,-1,x,y));
            if(encoded==null)s.showText(m.text);
            else{
                // Only hexadecimal font codes are emitted, never literal user input.
                String digits="0123456789ABCDEF";StringBuilder hex=new StringBuilder("<");
                for(byte v:encoded)hex.append(digits.charAt((v>>4)&15)).append(digits.charAt(v&15));
                s.appendRawCommands(hex.append("> Tj\n").toString());
            }
            s.endText();
            if((m.style&4)!=0){
                s.setStrokingColor(Color.red(m.color)/255f,Color.green(m.color)/255f,Color.blue(m.color)/255f);
                s.setLineWidth(Math.max(.38f,size*.055f));s.moveTo(x,y+size*.115f);s.lineTo(x+scale*length,y+size*.115f);s.stroke();
            }
        }
    }
}
